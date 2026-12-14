// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A missing dependency makes validation negative. An independently resolvable
//! coding may supply diagnostic display metadata, never a membership decision.
use super::*;

pub(super) enum Missing {
    Import(String),
    System {
        uri: String,
        version: Option<String>,
        default: Option<String>,
    },
}

impl Missing {
    pub(super) fn validate(
        &self,
        set: &Set<'_>,
        input: &OperationInput,
    ) -> Result<Value, FhirError> {
        let get = |k| param(&input.params, k);
        let concept = input.subject.as_ref().filter(|v| v.get("coding").is_some());
        let mut parts = Vec::new();
        let mut issues = Vec::new();
        let mut codings = Vec::new();
        if let Some(cc) = concept {
            parts.push(json!({"name":"codeableConcept","valueCodeableConcept":cc}));
            for (i, c) in cc["coding"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .enumerate()
            {
                codings.push(Candidate {
                    system: string(c, "system")?,
                    version: c["version"].as_str(),
                    code: string(c, "code")?,
                    display: c["display"].as_str(),
                    path: format!("CodeableConcept.coding[{i}]."),
                });
            }
        } else {
            let system = get("system").ok_or_else(invalid)?;
            let code = get("code").ok_or_else(invalid)?;
            parts.push(json!({"name":"code","valueCode":code}));
            parts.push(json!({"name":"system","valueUri":system}));
            codings.push(Candidate {
                system,
                code,
                version: get("systemVersion"),
                display: get("display"),
                path: if input.subject.is_some() {
                    "Coding.".into()
                } else {
                    String::new()
                },
            });
        }

        let (preferred, show_display) = match self {
            Self::Import(text) => {
                let mut problem = issue(
                    "error",
                    "not-found",
                    "not-found",
                    "Unable_to_resolve_value_Set_",
                    "",
                    text.clone(),
                );
                problem.as_object_mut().unwrap().remove("location");
                problem.as_object_mut().unwrap().remove("expression");
                issues.push(problem);
                (None, concept.is_none())
            }
            Self::System {
                uri,
                version,
                default,
            } => {
                let affected = codings.iter().find(|c| c.system == uri);
                if affected.is_none()
                    && codings.len() == 1
                    && !set
                        .resources
                        .iter()
                        .any(|r| r["resourceType"] == "CodeSystem" && r["url"] == codings[0].system)
                {
                    let (mut outside, errors, _) = set.outside_system(&codings[0]);
                    if concept.is_some() {
                        outside.retain(|p| p["name"] == "x-unknown-system");
                        outside.extend(parts);
                    }
                    return Ok(validation_result(outside, errors, false));
                }
                let path = affected.map_or("ValueSet.compose.include.", |c| c.path.as_str());
                let (id,text,target)=match version {
                    Some(v)=>("UNKNOWN_CODESYSTEM_VERSION",unknown_version(&set.resources,uri,v,"the code cannot be validated"),format!("{uri}|{v}")),
                    None=>("UNKNOWN_CODESYSTEM",format!("A definition for CodeSystem '{uri}' could not be found, so the code cannot be validated"),uri.clone()),
                };
                issues.push(issue(
                    "error",
                    "not-found",
                    "not-found",
                    id,
                    &format!("{path}system"),
                    text,
                ));
                parts.push(json!({"name":"x-caused-by-unknown-system","valueCanonical":target}));
                if let (Some(required), Some(given)) = (version, affected.and_then(|c| c.version)) {
                    if required != given {
                        issues.push(issue("error","invalid","vs-invalid","VALUESET_VALUE_MISMATCH",&format!("{path}version"),format!("The code system '{uri}' version '{required}' in the ValueSet include is different to the one in the value ('{given}')")));
                    }
                }
                (default.as_deref(), affected.is_some())
            }
        };
        if show_display && codings.len() == 1 {
            let c = &codings[0];
            if let Ok(source) = composition::resolve_resource(
                &set.resources,
                "CodeSystem",
                c.system,
                c.version.or(preferred),
            )
            .and_then(System::new)
            {
                if let Some(code) = source.canonical_code(c.code) {
                    if let Some((label, _)) =
                        source.display(source.concepts[code], set.display_language.as_deref())
                    {
                        parts.push(json!({"name":"display","valueString":label}));
                    }
                    if let (None, Some(v)) = (concept, source.version) {
                        parts.push(json!({"name":"version","valueString":v}));
                    }
                }
            }
        }
        Ok(validation_result(parts, issues, false))
    }
}
