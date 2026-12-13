// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Resolve only resources supplied in this request. Never fetch a canonical,
//! write to the database or fall back to an installed terminology.
use super::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub(super) fn valid_uuid(value: &Value) -> bool {
    value
        .as_str()
        .and_then(|s| s.strip_prefix("urn:uuid:"))
        .is_some_and(|s| {
            s.len() == 36
                && s.bytes().enumerate().all(|(i, b)| {
                    if matches!(i, 8 | 13 | 18 | 23) {
                        b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }
                })
        })
}

pub(crate) struct Set<'a> {
    url: &'a str,
    system: &'a str,
    version: Option<&'a str>,
    language: &'a str,
    concepts: HashMap<&'a str, &'a Value>,
    members: HashSet<&'a str>,
    order: Vec<&'a str>,
    definition: &'a Value,
    source: &'a Value,
}

fn invalid() -> FhirError {
    FhirError::invalid("tx-resource requires an unambiguous ValueSet and a complete case-sensitive CodeSystem with supported composition")
}

fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str, FhirError> {
    v[key]
        .as_str()
        .filter(|s| valid_fhir_string(s, false) && s.len() <= 4096)
        .ok_or_else(invalid)
}

fn only(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|o| o.keys().all(|k| keys.contains(&k.as_str())))
}

impl<'a> Set<'a> {
    pub(super) fn new(
        selector: Option<&str>,
        resources: &[&'a Value],
        registry: &ValueSetRegistry,
    ) -> Result<Self, FhirError> {
        if resources.len() > 64 {
            return Err(invalid());
        }
        let mut index = HashMap::new();
        for &resource in resources {
            let kind = string(resource, "resourceType")?;
            let uri = string(resource, "url")?;
            let version = resource
                .get("version")
                .map(|_| string(resource, "version"))
                .transpose()?;
            if !matches!(kind, "ValueSet" | "CodeSystem")
                || !valid_fhir_uri(uri)
                || index.insert((kind, uri, version), resource).is_some()
            {
                return Err(invalid());
            }
        }
        let resolve = |kind: &str, uri: &str, version: Option<&str>| {
            let mut matches = index.iter().filter(|((k, u, v), _)| {
                *k == kind && *u == uri && (version.is_none() || *v == version)
            });
            let (_, result) = matches.next().ok_or_else(invalid)?;
            if matches.next().is_some() {
                return Err(FhirError::invalid("ambiguous tx-resource version"));
            }
            Ok(*result)
        };
        let vs = resolve("ValueSet", selector.ok_or_else(invalid)?, None)?;
        let [group] = vs["compose"]["include"]
            .as_array()
            .ok_or_else(invalid)?
            .as_slice()
        else {
            return Err(invalid());
        };
        let pin = group
            .get("version")
            .map(|_| string(group, "version"))
            .transpose()?;
        let cs = resolve("CodeSystem", string(group, "system")?, pin)?;
        let system = string(cs, "url")?;
        let url = string(vs, "url")?;
        if cs["resourceType"] != "CodeSystem"
            || vs["resourceType"] != "ValueSet"
            || cs["content"] != "complete"
            || cs["caseSensitive"] != true
            || !valid_fhir_uri(system)
            || !valid_fhir_uri(url)
            || selector != Some(url)
            || fhir::system_to_internal(system).is_some()
            || registry.resolve_url(url).is_some()
            || parse_implicit(url).is_some()
            || [cs, vs].iter().any(|v| {
                v.get("modifierExtension").is_some()
                    || v.get("implicitRules").is_some()
                    || v["status"] != "active"
            })
            || vs.get("expansion").is_some()
            || !only(&vs["compose"], &["include", "exclude", "inactive"])
            || !only(group, &["system", "version", "concept"])
        {
            return Err(invalid());
        }
        let version = cs
            .get("version")
            .map(|_| string(cs, "version"))
            .transpose()?;
        let language = cs
            .get("language")
            .map(|_| string(cs, "language"))
            .transpose()?
            .unwrap_or("und");
        let mut concepts = HashMap::new();
        let mut pending: Vec<_> = cs["concept"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .rev()
            .collect();
        let mut order = Vec::new();
        while let Some(concept) = pending.pop() {
            let code = string(concept, "code")?;
            order.push(code);
            if !valid_fhir_code(code)
                || concept.get("modifierExtension").is_some()
                || concepts.insert(code, concept).is_some()
            {
                return Err(invalid());
            }
            // Repeated validation items can refer to the same concept.
            // Bound shared strings before copying them into each response.
            if concept.get("display").is_some() {
                string(concept, "display")?;
            }
            if let Some(properties) = concept.get("property") {
                let mut seen = HashSet::new();
                for property in properties.as_array().ok_or_else(invalid)? {
                    let key = string(property, "code")?;
                    if property.get("modifierExtension").is_some()
                        || matches!(key, "status" | "inactive") && !seen.insert(key)
                    {
                        return Err(invalid());
                    }
                    match key {
                        "status" if !valid_fhir_code(string(property, "valueCode")?) => {
                            return Err(invalid())
                        }
                        "inactive" if !property["valueBoolean"].is_boolean() => {
                            return Err(invalid())
                        }
                        _ => {}
                    }
                }
            }
            if concept.get("concept").is_some() {
                pending.extend(
                    concept["concept"]
                        .as_array()
                        .ok_or_else(invalid)?
                        .iter()
                        .rev(),
                );
            }
        }
        let list = |group: &'a Value| -> Result<Vec<&'a str>, FhirError> {
            let entries = group["concept"]
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or_else(invalid)?;
            entries
                .iter()
                .map(|item| {
                    let code = string(item, "code")?;
                    if !only(item, &["code"]) || !concepts.contains_key(code) {
                        return Err(invalid());
                    }
                    Ok(code)
                })
                .collect()
        };
        if group.get("concept").is_some() {
            order = list(group)?;
        }
        let mut members: HashSet<_> = order.iter().copied().collect();
        if members.len() != order.len() {
            return Err(invalid());
        }
        if let Some(excluded) = vs["compose"].get("exclude") {
            for ex in excluded.as_array().ok_or_else(invalid)? {
                if !only(ex, &["system", "concept"]) || ex["system"] != system {
                    return Err(invalid());
                }
                for code in list(ex)? {
                    members.remove(code);
                }
            }
        }
        if let Some(allow) = vs["compose"].get("inactive") {
            if !allow.as_bool().ok_or_else(invalid)? {
                members.retain(|code| !inactive(concepts[code]));
            }
        }
        order.retain(|code| members.contains(code));
        Ok(Self {
            source: cs,
            order,
            definition: vs,
            url,
            system,
            version,
            language,
            concepts,
            members,
        })
    }

    pub(super) fn validate(
        &self,
        input: &OperationInput,
        lenient: bool,
    ) -> Result<Value, FhirError> {
        let get = |key| param(&input.params, key);
        let system = self.system;
        if input.params.iter().any(|(k, _)| {
            !matches!(
                k.as_str(),
                "url" | "system" | "systemVersion" | "code" | "display"
            )
        }) {
            return Err(FhirError::invalid(
                "unsupported transient validation control",
            ));
        }
        if get("system") != Some(system)
            || get("systemVersion").is_some_and(|v| Some(v) != self.version)
        {
            return Err(FhirError::invalid(
                "coding does not match the supplied CodeSystem and version",
            ));
        }
        let code = get("code").ok_or_else(|| FhirError::invalid("missing code"))?;
        validate_any(
            code,
            get("display"),
            &input.alternatives,
            |code, display| self.check(code, display, lenient),
        )
    }

    fn check(
        &self,
        code: &str,
        display_input: Option<&str>,
        lenient: bool,
    ) -> Result<Value, FhirError> {
        let system = self.system;
        let mut valid = self.members.contains(code);
        let mut parts = vec![
            json!({"name":"code","valueCode":code}),
            json!({"name":"system","valueUri":system}),
        ];
        if let Some(version) = self.version {
            parts.push(json!({"name":"version","valueString":version}));
        }
        let mut issues = Vec::new();
        if !valid {
            let label = display_input
                .map(|s| format!(" ('{s}')"))
                .unwrap_or_default();
            issues.push(issue("error","code-invalid","not-in-vs","None_of_the_provided_codes_are_in_the_value_set_one","Coding.code",
                format!("The provided code '{system}#{code}{label}' was not found in the value set '{}'",self.url)));
        }
        if let Some(c) = self.concepts.get(code) {
            if let Some(display) = c["display"].as_str() {
                parts.push(json!({"name":"display","valueString":display}));
                if let Some(given) = display_input {
                    let synonym = c["designation"]
                        .as_array()
                        .is_some_and(|ds| ds.iter().any(|d| d["value"] == given));
                    if given != display && !synonym {
                        valid &= lenient;
                        issues.push(issue(if lenient {"warning"}else{"error"},"invalid","invalid-display","Display_Name_for__should_be_one_of__instead_of","Coding.display",
                            format!("Wrong Display Name '{given}' for {system}#{code}. Valid display is '{display}' ({}) (for the language(s) '--')",self.language)));
                    }
                }
            } else if display_input.is_some() {
                return Err(FhirError::invalid("CodeSystem has no display to validate"));
            }
            let properties = c["property"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let status = properties
                .iter()
                .find(|p| p["code"] == "status")
                .and_then(|p| p["valueCode"].as_str());
            if let Some(status) = status {
                parts.push(json!({"name":"status","valueCode":status}));
            }
            if inactive(c) {
                parts.push(json!({"name":"inactive","valueBoolean":true}));
                let description = status
                    .map(|s| format!("a status of {s} and inactive"))
                    .unwrap_or_else(|| "inactive status".into());
                issues.push(issue(
                    "warning",
                    "business-rule",
                    "code-comment",
                    "INACTIVE_CONCEPT_FOUND",
                    "Coding",
                    format!(
                        "The concept '{code}' has {description} and its use should be reviewed"
                    ),
                ));
            }
        }
        if !issues.is_empty() {
            let messages = issues
                .iter()
                .filter_map(|i| i["details"]["text"].as_str())
                .collect::<Vec<_>>()
                .join("; ");
            parts.push(json!({"name":"message","valueString":messages}));
            parts.push(json!({"name":"issues","resource":{"resourceType":"OperationOutcome","issue":issues}}));
        }
        parts.push(json!({"name":"result","valueBoolean":valid}));
        Ok(fhir::parameters(parts))
    }

    pub(super) fn expand(&self, params: &[(String, String)]) -> Result<Value, FhirError> {
        if let Some((key, _)) = params.iter().find(|(key, _)| {
            !matches!(
                key.as_str(),
                "url"
                    | "activeOnly"
                    | "excludeNested"
                    | "count"
                    | "offset"
                    | "includeDefinition"
                    | "includeDesignations"
            )
        }) {
            return Err(FhirError::invalid(format!(
                "unsupported transient expansion parameter `{key}`"
            )));
        }
        let (count, offset, designations, _) = pagination(params)?;
        let active = flag(params, "activeOnly");
        let mut total = 0;
        let mut contains = Vec::new();
        for code in &self.order {
            let c = self.concepts[code];
            let retired = inactive(c);
            if active && retired {
                continue;
            }
            total += 1;
            if total <= offset || contains.len() >= count {
                continue;
            }
            let mut item = json!({"system":self.system,"code":code});
            if let Some(display) = c.get("display") {
                item["display"] = display.clone();
            }
            if retired {
                item["inactive"] = json!(true);
            }
            if c["property"].as_array().is_some_and(|ps| {
                ps.iter()
                    .any(|p| p["code"] == "notSelectable" && p["valueBoolean"] == true)
            }) {
                item["abstract"] = json!(true);
            }
            if designations {
                if let Some(ds) = c.get("designation") {
                    item["designation"] = ds.clone();
                }
            }
            contains.push(item);
        }
        // Don't reflect user-supplied narrative, contained resources or extensions.
        let mut result = json!({"resourceType":"ValueSet"});
        for key in [
            "id",
            "url",
            "version",
            "name",
            "title",
            "status",
            "experimental",
            "date",
            "publisher",
        ] {
            if let Some(value) = self.definition.get(key) {
                if (key == "experimental" && !value.is_boolean())
                    || (key != "experimental" && !value.is_string())
                {
                    return Err(invalid());
                }
                result[key] = value.clone();
            }
        }
        if flag(params, "includeDefinition") {
            result["compose"] = self.definition["compose"].clone();
        }
        let used = self
            .version
            .map(|v| format!("{}|{v}", self.system))
            .unwrap_or_else(|| self.system.to_string());
        let mut controls = vec![
            json!({"name":"excludeNested","valueBoolean":true}),
            json!({"name":"used-codesystem","valueUri":used}),
        ];
        for key in ["activeOnly", "includeDesignations"] {
            if param(params, key).is_some() {
                controls.push(json!({"name":key,"valueBoolean":flag(params,key)}));
            }
        }
        // Content-addressed UUIDv8: pages from the same expansion share an
        // identifier, even though their offsets and timestamps differ.
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::digest(
            serde_json::to_vec(&(
                "sct-flat-v1",
                self.definition,
                self.source,
                active,
                designations,
            ))
            .map_err(|_| invalid())?,
        );
        hash[6] = (hash[6] & 15) | 0x80;
        hash[8] = (hash[8] & 63) | 0x80;
        let hex = format!(
            "{:032x}",
            u128::from_be_bytes(hash[..16].try_into().expect("SHA-256 prefix"))
        );
        let identifier = format!(
            "urn:uuid:{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        );
        result["expansion"] = json!({"identifier":identifier,"timestamp":chrono::Utc::now().to_rfc3339(),"total":total,"offset":offset,"parameter":controls});
        if !contains.is_empty() {
            result["expansion"]["contains"] = Value::Array(contains);
        }
        Ok(result)
    }
}

fn inactive(c: &Value) -> bool {
    c["property"].as_array().is_some_and(|ps| {
        ps.iter().any(|p| {
            (p["code"] == "inactive" && p["valueBoolean"] == true)
                || (p["code"] == "status"
                    && matches!(p["valueCode"].as_str(), Some("retired" | "inactive")))
        })
    })
}

fn issue(severity: &str, code: &str, kind: &str, id: &str, path: &str, text: String) -> Value {
    json!({"severity":severity,"code":code,"details":{"coding":[{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":kind}],"text":text},
        "expression":[path],"location":[path],"extension":[{"url":"http://hl7.org/fhir/StructureDefinition/operationoutcome-message-id","valueString":id}]})
}
