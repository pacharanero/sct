// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Resolve only resources supplied in this request. Never fetch a canonical,
//! write to the database or fall back to an installed terminology.
use super::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
mod composition;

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
    display_language: Option<String>,
    systems: Vec<System<'a>>,
    members: HashSet<Member<'a>>,
    order: Vec<Member<'a>>,
    definition: &'a Value,
}

type Member<'a> = (usize, &'a str);

struct System<'a> {
    system: &'a str,
    version: Option<&'a str>,
    language: &'a str,
    property_hierarchy: bool,
    concepts: HashMap<&'a str, &'a Value>,
    order: Vec<&'a str>,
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

impl<'a> System<'a> {
    fn display(&self, c: &'a Value, language: Option<&str>) -> Option<(&'a str, &'a str)> {
        let primary = c["display"].as_str().map(|d| (d, self.language));
        for preference in language.unwrap_or("*").split(',').map(str::trim) {
            if primary.is_some() && language_matches(preference, self.language) {
                return primary;
            }
            for d in c["designation"].as_array().into_iter().flatten() {
                let tag = d["language"].as_str().unwrap_or(self.language);
                if language_matches(preference, tag) {
                    return Some((d["value"].as_str()?, tag));
                }
            }
        }
        primary
    }

    fn designations(
        &self,
        c: &Value,
        display: Option<(&str, &str)>,
        tags: &[String],
    ) -> Vec<Value> {
        let mut selected = vec![];
        let translated = display.is_some_and(|(value, _)| c["display"] != value);
        // With no explicit filter return the alternatives to the chosen display.
        // An explicit selector can also ask for the chosen designation itself.
        if translated && tags.is_empty() {
            if let Some(original) = c["display"].as_str() {
                selected.push(json!({"language":self.language,"value":original,"use":{
                    "system":"http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra","code":"preferredForLanguage"
                }}));
            }
        }
        for d in c["designation"].as_array().into_iter().flatten() {
            let lang = d["language"].as_str().unwrap_or(self.language);
            if tags.is_empty() {
                if translated
                    && display.is_some_and(|(value, tag)| d["value"] == value && lang == tag)
                {
                    continue;
                }
            } else if !tags.iter().any(|tag| match tag.split_once('|') {
                Some(("urn:ietf:bcp:47", l)) => language_matches(l, lang),
                Some((system, usage)) => d["use"]["system"] == system && d["use"]["code"] == usage,
                None => tag == "*" || language_matches(tag, lang),
            }) {
                continue;
            }
            selected.push(d.clone());
        }
        selected
    }

    fn new(cs: &'a Value) -> Result<Self, FhirError> {
        let system = string(cs, "url")?;
        if cs["resourceType"] != "CodeSystem"
            || cs["content"] != "complete"
            || cs["caseSensitive"] != true
            || cs.get("supplements").is_some()
            || !valid_fhir_uri(system)
            || fhir::system_to_internal(system).is_some()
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
        language_tag(language)?;
        let mut property_hierarchy = false;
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
            if let Some(designations) = concept.get("designation") {
                for d in designations.as_array().ok_or_else(invalid)? {
                    string(d, "value")?;
                    if !only(d, &["language", "use", "value"]) {
                        return Err(invalid());
                    }
                    if d.get("language").is_some() {
                        language_tag(string(d, "language")?)?;
                    }
                    if let Some(usage) = d.get("use") {
                        if !only(usage, &["system", "code", "display", "version"])
                            || !valid_fhir_uri(string(usage, "system")?)
                            || !valid_fhir_code(string(usage, "code")?)
                        {
                            return Err(invalid());
                        }
                        for key in ["display", "version"] {
                            if usage.get(key).is_some() {
                                string(usage, key)?;
                            }
                        }
                    }
                }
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
                        "parent" | "child" | "subsumedBy" => property_hierarchy = true,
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
        Ok(Self {
            source: cs,
            order,
            system,
            version,
            language,
            property_hierarchy,
            concepts,
        })
    }
}

impl Set<'_> {
    pub(super) fn validate(
        &self,
        input: &OperationInput,
        lenient: bool,
    ) -> Result<Value, FhirError> {
        let get = |key| param(&input.params, key);
        let (idx, source) = self
            .systems
            .iter()
            .enumerate()
            .find(|(_, s)| Some(s.system) == get("system"))
            .ok_or_else(invalid)?;
        if input.params.iter().any(|(k, _)| {
            !matches!(
                k.as_str(),
                "url"
                    | "system"
                    | "systemVersion"
                    | "code"
                    | "display"
                    | "displayLanguage"
                    | "valueSetVersion"
                    | "system-version"
                    | "check-system-version"
                    | "force-system-version"
            )
        }) {
            return Err(FhirError::invalid(
                "unsupported transient validation control",
            ));
        }
        if get("systemVersion").is_some_and(|v| Some(v) != source.version) {
            return Err(FhirError::invalid(
                "coding does not match the supplied CodeSystem and version",
            ));
        }
        let code = get("code").ok_or_else(|| FhirError::invalid("missing code"))?;
        let language = self.display_language.as_deref();
        validate_any(
            code,
            get("display"),
            &input.alternatives,
            |code, display| self.check(idx, code, display, lenient, language),
        )
    }

    fn check(
        &self,
        idx: usize,
        code: &str,
        display_input: Option<&str>,
        lenient: bool,
        language: Option<&str>,
    ) -> Result<Value, FhirError> {
        let source = &self.systems[idx];
        let system = source.system;
        let mut valid = self.members.contains(&(idx, code));
        let mut parts = vec![
            json!({"name":"code","valueCode":code}),
            json!({"name":"system","valueUri":system}),
        ];
        if let Some(version) = source.version {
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
        if let Some(c) = source.concepts.get(code) {
            if let Some((display, lang)) = source.display(c, language) {
                parts.push(json!({"name":"display","valueString":display}));
                if let Some(given) = display_input {
                    let allowed = |tag: &str| {
                        language
                            .is_none_or(|l| l.split(',').any(|p| language_matches(p.trim(), tag)))
                    };
                    let primary = c["display"] == given && allowed(source.language);
                    let synonym = c["designation"].as_array().is_some_and(|ds| {
                        ds.iter().any(|d| {
                            d["value"] == given
                                && allowed(d["language"].as_str().unwrap_or(source.language))
                        })
                    });
                    if !primary && !synonym {
                        valid &= lenient;
                        issues.push(issue(if lenient {"warning"}else{"error"},"invalid","invalid-display","Display_Name_for__should_be_one_of__instead_of","Coding.display",
                            format!("Wrong Display Name '{given}' for {system}#{code}. Valid display is '{display}' ({lang}) (for the language(s) '{}')",language.unwrap_or("--"))));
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
                    | "system-version"
                    | "check-system-version"
                    | "force-system-version"
                    | "valueSetVersion"
                    | "displayLanguage"
                    | "designation"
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
        let tags = params_all(params, "designation");
        let designations = designations || !tags.is_empty();
        let language = self.display_language.as_deref();
        if tags.len() > 64 {
            return Err(FhirError::invalid("too many designation selectors"));
        }
        let active = flag(params, "activeOnly");
        let mut total = 0;
        let mut contains = Vec::new();
        for &(idx, code) in &self.order {
            let source = &self.systems[idx];
            let c = source.concepts[code];
            let retired = inactive(c);
            if active && retired {
                continue;
            }
            total += 1;
            if total <= offset || contains.len() >= count {
                continue;
            }
            let mut item = json!({"system":source.system,"code":code});
            let chosen = source.display(c, language);
            if let Some((display, _)) = chosen {
                item["display"] = json!(display);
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
                let selected = source.designations(c, chosen, &tags);
                if !selected.is_empty() {
                    item["designation"] = Value::Array(selected);
                }
            }
            contains.push(item);
        }
        // Don't reflect user-supplied narrative, contained resources or extensions.
        let mut result = json!({"resourceType":"ValueSet"});
        for key in [
            "id",
            "language",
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
        let mut controls = vec![json!({"name":"excludeNested","valueBoolean":true})];
        for source in &self.systems {
            let used = source
                .version
                .map(|v| format!("{}|{v}", source.system))
                .unwrap_or_else(|| source.system.to_owned());
            controls.push(json!({"name":"used-codesystem","valueUri":used}));
        }
        if let Some(language) = language {
            controls.push(json!({"name":"displayLanguage","valueCode":language}));
        }
        for tag in &tags {
            controls.push(json!({"name":"designation","valueString":tag}));
        }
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
                "sct-flat-v2",
                self.definition,
                self.systems.iter().map(|s| s.source).collect::<Vec<_>>(),
                &self.order,
                language,
                tags,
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

fn language_tag(tag: &str) -> Result<&str, FhirError> {
    if tag.len() > 64
        || !tag.split('-').enumerate().all(|(i, part)| {
            (1..=8).contains(&part.len())
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
        })
    {
        return Err(FhirError::invalid("expected a single language tag"));
    }
    Ok(tag)
}

fn language_matches(requested: &str, actual: &str) -> bool {
    requested == "*"
        || actual.eq_ignore_ascii_case(requested)
        || actual
            .get(..requested.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(requested))
            && actual.as_bytes().get(requested.len()) == Some(&b'-')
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
