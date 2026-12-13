// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A closed, request-local pair of resources. No canonical resolution, disk
//! writes, external fetches or fallback to installed content.
use super::*;
use std::collections::HashMap;

pub(crate) struct Set<'a> {
    url: &'a str,
    system: &'a str,
    version: Option<&'a str>,
    language: &'a str,
    concepts: HashMap<&'a str, &'a Value>,
    members: HashSet<&'a str>,
}

fn invalid() -> FhirError {
    FhirError::invalid("tx-resource requires one complete case-sensitive CodeSystem and one matching explicit ValueSet")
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
        let [a, b] = resources else {
            return Err(invalid());
        };
        let (cs, vs) = if a["resourceType"] == "CodeSystem" {
            (*a, *b)
        } else {
            (*b, *a)
        };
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
            || !only(&vs["compose"], &["include"])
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
        let mut pending = vec![cs];
        while let Some(parent) = pending.pop() {
            for concept in parent["concept"].as_array().ok_or_else(invalid)? {
                let code = string(concept, "code")?;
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
                    pending.push(concept);
                }
            }
        }
        let [group] = vs["compose"]["include"]
            .as_array()
            .ok_or_else(invalid)?
            .as_slice()
        else {
            return Err(invalid());
        };
        if !only(group, &["system", "version", "concept"])
            || group["system"] != system
            || (group.get("version").is_some() && Some(string(group, "version")?) != version)
        {
            return Err(invalid());
        }
        let mut members = HashSet::new();
        for member in group["concept"].as_array().ok_or_else(invalid)? {
            let code = string(member, "code")?;
            if !only(member, &["code"]) || !concepts.contains_key(code) || !members.insert(code) {
                return Err(invalid());
            }
        }
        if members.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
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
        if get("system") != Some(system)
            || get("systemVersion").is_some_and(|v| Some(v) != self.version)
            || !input.alternatives.is_empty()
        {
            return Err(FhirError::invalid(
                "coding does not match the supplied CodeSystem and version",
            ));
        }
        let code = get("code").ok_or_else(|| FhirError::invalid("missing code"))?;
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
            let label = get("display")
                .map(|s| format!(" ('{s}')"))
                .unwrap_or_default();
            issues.push(issue("error","code-invalid","not-in-vs","None_of_the_provided_codes_are_in_the_value_set_one","Coding.code",
                format!("The provided code '{system}#{code}{label}' was not found in the value set '{}'",self.url)));
        }
        if let Some(c) = self.concepts.get(code) {
            if let Some(display) = c["display"].as_str() {
                parts.push(json!({"name":"display","valueString":display}));
                if let Some(given) = get("display") {
                    let synonym = c["designation"]
                        .as_array()
                        .is_some_and(|ds| ds.iter().any(|d| d["value"] == given));
                    if given != display && !synonym {
                        valid &= lenient;
                        issues.push(issue(if lenient {"warning"}else{"error"},"invalid","invalid-display","Display_Name_for__should_be_one_of__instead_of","Coding.display",
                            format!("Wrong Display Name '{given}' for {system}#{code}. Valid display is '{display}' ({}) (for the language(s) '--')",self.language)));
                    }
                }
            } else if get("display").is_some() {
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
            if matches!(status, Some("retired" | "inactive"))
                || properties
                    .iter()
                    .any(|p| p["code"] == "inactive" && p["valueBoolean"] == true)
            {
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
}

fn issue(severity: &str, code: &str, kind: &str, id: &str, path: &str, text: String) -> Value {
    json!({"severity":severity,"code":code,"details":{"coding":[{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":kind}],"text":text},
        "expression":[path],"location":[path],"extension":[{"url":"http://hl7.org/fhir/StructureDefinition/operationoutcome-message-id","valueString":id}]})
}
