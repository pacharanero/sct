// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! ValueSet/$batch-validate-code takes nested Parameters, not a FHIR Bundle.
//! Resolve the shared selector once, then isolate failures by input position.

use super::*;
use serde_json::{json, Value};
use std::collections::HashSet;

pub(super) async fn handle(
    State(st): State<AppState>,
    headers: HeaderMap,
    RawQuery(q): RawQuery,
    body: String,
) -> Response {
    if let Some(r) = reject_xml(&headers) {
        return r;
    }
    let Ok(permit) = st.batch_slots.clone().try_acquire_owned() else {
        return overloaded();
    };
    let deadline = request_deadline();
    let registry = st.registry.clone();
    let version = st.release_version.clone();
    run_db_with_schema(&st, move |conn, schema| {
        let _permit = permit;
        let root: Value = serde_json::from_str(&body)
            .map_err(|_| FhirError::invalid("expected a Parameters resource"))?;
        let entries = parameters(&root)?;
        let mut items = vec![];
        let mut resources = vec![];
        let mut selector = vec![];
        let mut lenient = None;
        let mut uuid = false;
        for entry in entries {
            match entry["name"].as_str() {
                Some("validation") => items.push(entry),
                Some("tx-resource") => resources.push(payload(entry, "resource")?),
                Some(
                    "url"
                    | "valueSet"
                    | "valueSetVersion"
                    | "default-valueset-version"
                    | "useSupplement"
                    | "system-version"
                    | "check-system-version"
                    | "force-system-version"
                    | "displayLanguage",
                ) => selector.push(entry),
                Some("lenient-display-validation") => set_lenient(&mut lenient, entry)?,
                Some("uuid") if !uuid => {
                    if !transient::valid_uuid(payload(entry, "valueUuid")?) {
                        return Err(FhirError::invalid("invalid batch uuid"));
                    }
                    uuid = true;
                }
                _ => return Err(FhirError::invalid("unknown or repeated batch control")),
            }
        }
        if !(1..=MAX_BATCH_ENTRIES).contains(&items.len()) {
            return Err(FhirError::invalid(format!(
                "expected 1 to {MAX_BATCH_ENTRIES} validation entries"
            )));
        }
        let mut shared = parse_operation_input(
            OperationKind::ValueSetValidateCode,
            &Method::POST,
            q.as_deref().unwrap_or_default(),
            &json!({"resourceType":"Parameters","parameter":selector}).to_string(),
        )?;
        validate_operation_values(OperationKind::ValueSetValidateCode, &shared.params)?;
        if shared.params.iter().any(|(k, _)| {
            !matches!(k.as_str(), "url" | "system-version")
                && (resources.is_empty()
                    || !matches!(
                        k.as_str(),
                        "valueSetVersion"
                            | "default-valueset-version"
                            | "useSupplement"
                            | "check-system-version"
                            | "force-system-version"
                            | "displayLanguage"
                    ))
        }) {
            return Err(FhirError::invalid("unsupported shared batch parameter"));
        }
        let url = param(&shared.params, "url");
        let pinned = inline_release_requested(&shared.params, shared.inline_value_set.as_ref());
        let target = if resources.is_empty() {
            if lenient.is_some() {
                return Err(FhirError::invalid(
                    "lenient display checks require transient resources",
                ));
            }
            check_installed_validation_versions(version.as_deref(), &shared.params)?;
            Target::resolve(
                &registry,
                url,
                shared.inline_value_set.take(),
                version.as_deref(),
            )?
        } else {
            Target::Transient(Box::new(transient::Set::new(
                &shared.params,
                &resources,
                &registry,
                OperationKind::ValueSetValidateCode,
                &headers,
                shared.inline_value_set.as_ref(),
            )?))
        };
        let mut output = Vec::with_capacity(items.len());
        for item in items {
            if Instant::now() >= deadline {
                return Err(FhirError::timeout("batch deadline exceeded"));
            }
            let result = parse_item(item, !resources.is_empty()).and_then(|(input, mode)| {
                if let Target::Transient(set) = &target {
                    set.validate(&input, mode.or(lenient).unwrap_or(false))
                } else {
                    if mode.is_some() {
                        return Err(FhirError::invalid("unsupported lenient-display-validation"));
                    }
                    target.validate(conn, schema, &input, version.as_deref(), pinned, deadline)
                }
            });
            let resource = match result {
                Ok(value) => value,
                Err(e) if e.status == 400 || e.status == 404 => {
                    let mut outcome = e.outcome();
                    outcome["issue"][0]["details"] = json!({"text": e.diagnostics});
                    outcome
                }
                Err(e) => return Err(e),
            };
            output.push(json!({"name":"validation","resource":resource}));
        }
        Ok(fhir::parameters(output))
    })
    .await
}

fn parameters(resource: &Value) -> Result<&[Value], FhirError> {
    if resource["resourceType"] != "Parameters"
        || resource.as_object().is_none_or(|o| {
            o.keys()
                .any(|k| !matches!(k.as_str(), "resourceType" | "parameter" | "id"))
        })
    {
        return Err(FhirError::invalid("expected a Parameters resource"));
    }
    resource["parameter"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| FhirError::invalid("expected a parameter array"))
}

fn payload<'a>(entry: &'a Value, key: &str) -> Result<&'a Value, FhirError> {
    if entry
        .as_object()
        .is_some_and(|o| o.len() == 2 && o.contains_key(key))
    {
        return Ok(&entry[key]);
    }
    Err(FhirError::invalid(format!(
        "expected exactly one {key} payload"
    )))
}

fn set_lenient(flag: &mut Option<bool>, entry: &Value) -> Result<(), FhirError> {
    if flag.is_some() {
        return Err(FhirError::invalid("repeated lenient-display-validation"));
    }
    *flag = Some(
        payload(entry, "valueBoolean")?
            .as_bool()
            .ok_or_else(|| FhirError::invalid("expected a boolean"))?,
    );
    Ok(())
}

fn parse_item(entry: &Value, transient: bool) -> Result<(OperationInput, Option<bool>), FhirError> {
    let mut entries = Vec::new();
    let mut mode = None;
    let params = parameters(payload(entry, "resource")?)?;
    if !params.iter().any(|p| {
        matches!(
            p["name"].as_str(),
            Some("coding" | "codeableConcept" | "code")
        )
    }) {
        // Standard HL7 terminology runner diagnostic for a missing subject.
        return Err(FhirError::invalid("Unable to find code to validate (looked for coding | codeableConcept | code+system | code+inferSystem in parameters"));
    }
    for p in params {
        match p["name"].as_str() {
            Some("lenient-display-validation") => set_lenient(&mut mode, p)?,
            Some(
                "code" | "coding" | "codeableConcept" | "display" | "system" | "systemVersion",
            ) => entries.push(p),
            Some("abstract" | "activeOnly" | "inferSystem" | "valueset-membership-only")
                if transient =>
            {
                entries.push(p)
            }
            _ => return Err(FhirError::invalid("unexpected validation parameter")),
        }
    }
    let op = OperationKind::ValueSetValidateCode;
    let input = parse_operation_parameters(
        op,
        &Method::POST,
        "",
        &json!({"resourceType":"Parameters","parameter":entries}).to_string(),
        transient,
    )?;
    validate_operation_values(op, &input.params)?;
    Ok((input, mode))
}

pub(super) enum Target<'a> {
    Members(HashSet<String>, String),
    Ecl(Option<String>),
    InlineConstraint {
        expression: String,
        canonical: String,
    },
    Transient(Box<transient::Set<'a>>),
}

impl Target<'_> {
    pub(super) fn resolve(
        registry: &ValueSetRegistry,
        url: Option<&str>,
        inline: Option<Value>,
        loaded_version: Option<&str>,
    ) -> Result<Self, FhirError> {
        if let Some(v) = inline {
            if url.is_some() {
                return Err(FhirError::invalid("conflicting ValueSet selectors: supply either `url` or inline `valueSet`, not both"));
            }
            let set = parse_inline_value_set(v, loaded_version)?;
            return Ok(match set.target {
                InlineValueSetTarget::Members(m) => {
                    Self::Members(m.into_iter().map(|(id, _)| id).collect(), set.canonical)
                }
                InlineValueSetTarget::Ecl(Some(expression)) => {
                    let mut canonical = set.canonical;
                    if let Some(version) = set.definition["version"].as_str() {
                        canonical.push('|');
                        canonical.push_str(version);
                    }
                    Self::InlineConstraint {
                        expression,
                        canonical,
                    }
                }
                InlineValueSetTarget::Ecl(None) => Self::Ecl(None),
            });
        }
        let url=url.ok_or_else(||FhirError::invalid("`url` or inline `valueSet` parameter is required (the ValueSet to validate against)"))?;
        if let Some(v) = registry.resolve_url(url) {
            return Ok(Self::Members(
                v.members.iter().map(|(id, _)| id.clone()).collect(),
                v.canonical_url.clone(),
            ));
        }
        parse_implicit_ecl(url)
            .map(|e| Self::Ecl(Some(e)))
            .ok_or_else(|| {
                FhirError::not_found(format!(
                    "ValueSet '{url}' not found and not an implicit ECL value set"
                ))
            })
    }

    pub(super) fn validate(
        &self,
        c: &mut Connection,
        schema: &mut TctSchema,
        input: &OperationInput,
        version: Option<&str>,
        pinned: bool,
        deadline: Instant,
    ) -> Result<Value, FhirError> {
        let params = &input.params;
        ops::check_lookup_system(param(params, "system"))?;
        check_installed_validation_versions(version, params)?;
        let code = param(params, "code")
            .ok_or_else(|| FhirError::invalid("`code` parameter is required"))?;
        validate_any(
            code,
            param(params, "display"),
            &input.alternatives,
            |code, display| {
                let mut response = match self {
                    Self::Members(m, url) => ops::validate_code_in_set(c, m, code, url, display),
                    Self::InlineConstraint {
                        expression,
                        canonical,
                    } => ops::validate_constraint(
                        c,
                        schema,
                        expression,
                        code,
                        Some(deadline),
                        display,
                        Some(canonical),
                    ),
                    Self::Ecl(Some(ecl)) => ops::validate_constraint(
                        c,
                        schema,
                        ecl,
                        code,
                        Some(deadline),
                        display,
                        None,
                    ),
                    Self::Ecl(None) => ops::validate_code(c, code, display),
                    Self::Transient(_) => Err(FhirError::invalid("unexpected transient set")),
                }?;
                // Attach the identity of this alternative, not the first code
                // supplied by the caller. Preserve result as the first item.
                let expression = code.contains(':')
                    && matches!(self, Self::InlineConstraint { .. } | Self::Ecl(Some(_)));
                if expression || (pinned && version.is_some()) {
                    let parts = response["parameter"]
                        .as_array_mut()
                        .expect("validation parameters");
                    parts.extend([
                        json!({"name":"code","valueCode":code}),
                        json!({"name":"system","valueUri":fhir::SNOMED_SYSTEM}),
                    ]);
                    if let Some(release) = version {
                        parts.push(json!({"name":"version","valueString":release}));
                    }
                }
                Ok(response)
            },
        )
    }
}
