// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Resolve only resources supplied in this request. Never fetch a canonical,
//! write to the database or fall back to an installed terminology.
use super::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
mod code_system;
mod composition;
mod core_r4;
pub(super) use code_system::code_system;
mod display;
pub(super) mod properties;
mod supplement;
mod translate;
pub(super) use translate::translate;
mod unresolved;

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
    missing: Option<unresolved::Missing>,
    definitions: Vec<&'a Value>,
    annotations: HashMap<Member<'a>, &'a Value>,
    versions_match: bool,
    applied: Vec<(&'static str, String)>,
    resources: Vec<&'a Value>,
    // An alternate Coding may use a supplied system outside the composition.
    // Index it at most once per batch, without adding it to the membership set.
    alternatives: Vec<std::cell::OnceCell<Option<System<'a>>>>,
    url: String,
    display_language: Option<String>,
    systems: Vec<System<'a>>,
    members: HashSet<Member<'a>>,
    order: Vec<Member<'a>>,
    definition: &'a Value,
}

type Member<'a> = (usize, &'a str);

struct System<'a> {
    supplement: Option<&'a Value>,
    additions: HashMap<&'a str, &'a Value>,
    explicit_only: bool,
    version_origin: Option<(String, String)>,
    failed_check: Option<String>,
    system: &'a str,
    version: Option<&'a str>,
    language: &'a str,
    property_hierarchy: bool,
    boolean_properties: HashSet<&'a str>,
    abstract_property: Option<&'a str>,
    concepts: HashMap<&'a str, &'a Value>,
    folded: Option<HashMap<String, &'a str>>,
    order: Vec<&'a str>,
    source: &'a Value,
}

fn invalid() -> FhirError {
    FhirError::invalid("tx-resource requires an unambiguous ValueSet and a complete CodeSystem with explicit case sensitivity and supported composition")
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
    fn canonical_code(&self, input: &str) -> Option<&'a str> {
        match &self.folded {
            Some(index) => index.get(&input.to_ascii_lowercase()).copied(),
            None => self.concepts.get_key_value(input).map(|(&code, _)| code),
        }
    }

    // Absence from a fragment proves neither validity nor invalidity. Keep
    // that distinction even when inferring a system or checking membership only.
    // Clinical rationale and comparison with the HL7 test expectation:
    // https://pacharanero.github.io/sct/commands/serve/#unknown-codes-in-fragments
    fn validation_code(&self, input: &str, path: &str) -> Result<Option<&'a str>, FhirError> {
        let code = self.canonical_code(input);
        if code.is_none() && self.source["content"] == "fragment" {
            return Err(FhirError::invalid(format!(
                "Membership of '{input}' is unknown: '{}' is a CodeSystem fragment",
                canonical(self.source)?
            ))
            .at(path));
        }
        Ok(code)
    }

    fn is_abstract(&self, concept: &Value) -> bool {
        self.abstract_property
            .and_then(|key| boolean_property(concept, key))
            == Some(true)
    }
    fn display(&self, c: &'a Value, language: Option<&str>) -> Option<(&'a str, &'a str)> {
        let primary = c["display"].as_str().map(|d| (d, self.language));
        for preference in language.unwrap_or("*").split(',').map(str::trim) {
            if preference == "*; q=0" {
                return None;
            }
            if primary.is_some() && language_matches(preference, self.language) {
                return primary;
            }
            for d in self.values(c, "designation") {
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
        let translated =
            display.is_none_or(|(value, tag)| c["display"] != value || tag != self.language);
        // With no explicit filter return the alternatives to the chosen display.
        // An explicit selector can also ask for the chosen designation itself.
        if translated && tags.is_empty() {
            if let Some(original) = c["display"].as_str() {
                selected.push(json!({"language":self.language,"value":original,"use":{
                    "system":"http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra","code":"preferredForLanguage"
                }}));
            }
        }
        // Preserve historical designations with their status when explicitly
        // requested. Only current text can become a preferred display.
        for d in self.all_values(c, "designation") {
            let lang = d["language"].as_str().unwrap_or(self.language);
            if tags.is_empty() {
                if translated
                    && display.is_some_and(|(value, tag)| d["value"] == value && lang == tag)
                {
                    continue;
                }
            } else if !tags.iter().any(|tag| match tag.split_once('|') {
                // A coded designation selector names an exact language, unlike
                // a displayLanguage range (de may use a de-CH display).
                Some(("urn:ietf:bcp:47", l)) => l == "*" || l.eq_ignore_ascii_case(lang),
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
        Self::index(cs, false)
    }

    fn index(cs: &'a Value, allow_fragment: bool) -> Result<Self, FhirError> {
        let system = string(cs, "url")?;
        if cs["resourceType"] != "CodeSystem"
            || !(cs["content"] == "complete" || (allow_fragment && cs["content"] == "fragment"))
            || !cs["caseSensitive"].is_boolean()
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
        let mut boolean_properties = HashSet::new();
        let mut abstract_property = None;
        let mut declared = HashSet::new();
        if let Some(properties) = cs.get("property") {
            for p in properties.as_array().ok_or_else(invalid)? {
                let key = string(p, "code")?;
                if !declared.insert(key) || p.get("modifierExtension").is_some() {
                    return Err(invalid());
                }
                if p["type"] == "boolean" {
                    boolean_properties.insert(key);
                }
                let standard = p["uri"] == "http://hl7.org/fhir/concept-properties#notSelectable"
                    || key == "notSelectable";
                if standard && (p["type"] != "boolean" || abstract_property.replace(key).is_some())
                {
                    return Err(invalid());
                }
            }
        }
        if !declared.contains("notSelectable") && abstract_property.is_none() {
            abstract_property = Some("notSelectable");
            boolean_properties.insert("notSelectable");
        }
        let mut concepts = HashMap::new();
        let mut folded = (cs["caseSensitive"] == false).then(HashMap::new);
        let mut pending: Vec<_> = cs["concept"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .rev()
            .collect();
        let mut order = Vec::new();
        while let Some(concept) = pending.pop() {
            let code = string(concept, "code")?;
            if let Some(index) = &mut folded {
                // Avoid guessing a locale or merging two distinct concepts.
                if !code.is_ascii() || index.insert(code.to_ascii_lowercase(), code).is_some() {
                    return Err(FhirError::invalid(
                        "case-insensitive systems require unique ASCII codes after case folding",
                    ));
                }
            }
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
                    if !only(d, &["language", "use", "value", "extension"]) {
                        return Err(invalid());
                    }
                    if let Some(extensions) = d.get("extension") {
                        for e in extensions.as_array().ok_or_else(invalid)? {
                            if only(e,&["url","valueCode"]) && e["url"]=="http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status" && matches!(e["valueCode"].as_str(),Some("withdrawn"|"deprecated")) {continue;}
                            if !only(e, &["url", "valueId"])
                                || e["url"]
                                    != "http://hl7.org/fhir/StructureDefinition/coding-sctdescid"
                                || !string(e, "valueId")?.bytes().all(|b| b.is_ascii_digit())
                            {
                                return Err(invalid());
                            }
                        }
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
                        || (matches!(key, "status" | "inactive")
                            || boolean_properties.contains(key))
                            && !seen.insert(key)
                        || boolean_properties.contains(key)
                            && !property["valueBoolean"].is_boolean()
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
            supplement: None,
            additions: HashMap::new(),
            explicit_only: false,
            version_origin: None,
            failed_check: None,
            source: cs,
            order,
            system,
            version,
            language,
            property_hierarchy,
            boolean_properties,
            abstract_property,
            folded,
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
        if input.params.iter().any(|(k, _)| {
            !matches!(
                k.as_str(),
                "url"
                    | "abstract"
                    | "inferSystem"
                    | "valueset-membership-only"
                    | "activeOnly"
                    | "lenient-display-validation"
                    | "useSupplement"
                    | "default-valueset-version"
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
        let allow_abstract = get("abstract") != Some("false");
        let active_only = flag(&input.params, "activeOnly");
        let lenient = lenient || flag(&input.params, "lenient-display-validation");
        let infer = flag(&input.params, "inferSystem");
        let membership_only = flag(&input.params, "valueset-membership-only");
        if membership_only
            && (input
                .subject
                .as_ref()
                .is_none_or(|v| v.get("coding").is_none())
                || !allow_abstract
                || active_only
                || lenient)
        {
            return Err(FhirError::invalid("valueset-membership-only requires a CodeableConcept without additional validation controls"));
        }
        if infer && (input.subject.is_some() || get("system").is_some()) {
            return Err(FhirError::invalid(
                "inferSystem requires a primitive code without a system",
            ));
        }
        if input
            .subject
            .as_ref()
            .is_some_and(|s| s.get("coding").is_none() && s.get("system").is_none())
        {
            let code = get("code").ok_or_else(invalid)?;
            let problem=issue("warning","invalid","invalid-data","Coding_has_no_system__cannot_validate","Coding","Coding has no system. A code with no system has no defined meaning, and it cannot be validated. A system should be provided".into());
            return Ok(self.unidentified(code, "Coding.", problem));
        }
        if let Some(missing) = &self.missing {
            return missing.validate(self, input);
        }
        if let Some(subject) = input.subject.as_ref().filter(|v| v.get("coding").is_some()) {
            let codings = subject["coding"].as_array().ok_or_else(invalid)?;
            let mut failures = Vec::new();
            let mut unknown = Vec::new();
            let mut selected = None;
            for (index, coding) in codings.iter().enumerate() {
                let candidate = Candidate {
                    system: string(coding, "system")?,
                    code: string(coding, "code")?,
                    version: coding["version"].as_str(),
                    display: coding["display"].as_str(),
                    path: format!("CodeableConcept.coding[{index}]."),
                };
                let (parts, issues, valid) = if membership_only {
                    self.membership(&candidate)?
                } else {
                    self.check(&candidate, allow_abstract, lenient, active_only)?
                };
                for p in parts.iter().filter(|p| p["name"] == "x-unknown-system") {
                    if !unknown.contains(p) {
                        unknown.push(p.clone());
                    }
                }
                // A known alternate outside the set is informational. An
                // invalid code, version or display is still an error even if
                // another coding establishes membership.
                // A wrong display does not erase a known member's identity.
                let display_only = !issues.is_empty()
                    && issues
                        .iter()
                        .all(|i| i["details"]["coding"][0]["code"] == "invalid-display");
                if selected.is_none()
                    && (valid
                        || display_only
                        || (codings.len() == 1
                            && !parts.is_empty()
                            && issues.iter().all(|i| i["severity"] != "information")))
                {
                    selected = Some(parts);
                }
                failures.extend(issues);
            }
            if codings.len() > 1 {
                for i in &mut failures {
                    i.as_object_mut().unwrap().remove("location");
                }
            }
            if let Some(mut parts) = selected {
                let valid = !failures.iter().any(|i| i["severity"] == "error");
                if valid {
                    failures.retain(|i| i["details"]["coding"][0]["code"] != "this-code-not-in-vs");
                }
                parts.push(json!({"name":"codeableConcept","valueCodeableConcept":subject}));
                parts.extend(unknown);
                return Ok(validation_result(parts, failures, valid));
            }
            let mut general = issue(
                "error",
                "code-invalid",
                "not-in-vs",
                "TX_GENERAL_CC_ERROR_MESSAGE",
                "",
                format!("No valid coding was found for the value set '{}'", self.url),
            );
            general.as_object_mut().unwrap().remove("expression");
            general.as_object_mut().unwrap().remove("location");
            failures.insert(0, general);
            unknown.push(json!({"name":"codeableConcept","valueCodeableConcept":subject}));
            return Ok(validation_result(unknown, failures, false));
        }
        let code = get("code").ok_or_else(|| FhirError::invalid("missing code"))?;
        let system = if infer {
            let mut matches = std::collections::BTreeSet::new();
            for (idx, source) in self.systems.iter().enumerate() {
                if source.explicit_only
                    || get("systemVersion").is_some_and(|v| source.version != Some(v))
                {
                    continue;
                }
                if let Some(key) = source.validation_code(code, "code")? {
                    if self.members.contains(&(idx, key)) {
                        matches.insert(source.system);
                    }
                }
            }
            if matches.len() > 1 {
                let systems = matches.into_iter().collect::<Vec<_>>().join(", ");
                let problem=issue("error","not-found","cannot-infer","Unable_to_resolve_system__value_set_has_multiple_matches","code",format!("The System URI could not be determined for the code '{code}' in the ValueSet '{}': value set expansion has multiple matches: [{systems}]",self.url));
                return Ok(self.unidentified(code, "", problem));
            }
            let Some(system) = matches.into_iter().next() else {
                let systems = self
                    .systems
                    .iter()
                    .map(|s| s.system)
                    .collect::<Vec<_>>()
                    .join(", ");
                let issues = vec![
                    issue(
                        "error",
                        "code-invalid",
                        "not-in-vs",
                        "None_of_the_provided_codes_are_in_the_value_set_one",
                        "code",
                        format!(
                            "The provided code '{code}' was not found in the value set '{}'",
                            self.url
                        ),
                    ),
                    issue(
                        "error",
                        "not-found",
                        "cannot-infer",
                        "UNABLE_TO_INFER_CODESYSTEM",
                        "code",
                        format!("Unable to infer a CodeSystem for '{code}' from {systems}"),
                    ),
                ];
                return Ok(validation_result(
                    vec![json!({"name":"code","valueCode":code})],
                    issues,
                    false,
                ));
            };
            system
        } else {
            get("system").ok_or_else(invalid)?
        };
        let candidate = Candidate {
            system,
            code,
            version: get("systemVersion"),
            display: get("display"),
            path: if input.subject.is_some() {
                "Coding.".into()
            } else {
                String::new()
            },
        };
        let (parts, issues, valid) =
            self.check(&candidate, allow_abstract, lenient, active_only)?;
        Ok(validation_result(parts, issues, valid))
    }

    fn unidentified(&self, code: &str, path: &str, problem: Value) -> Value {
        let subject = Candidate {
            system: "",
            version: None,
            display: None,
            code,
            path: path.into(),
        };
        validation_result(
            vec![json!({"name":"code","valueCode":code})],
            vec![problem, subject.non_member(&self.url)],
            false,
        )
    }

    // Explicit membership-only checks do not certify the supplied display or
    // the validity of other codings. Match the exact system and any stated version.
    fn membership(
        &self,
        candidate: &Candidate<'_>,
    ) -> Result<(Vec<Value>, Vec<Value>, bool), FhirError> {
        for (idx, source) in self.systems.iter().enumerate() {
            if source.system != candidate.system
                || candidate.version.is_some_and(|v| Some(v) != source.version)
                || (source.explicit_only && candidate.version.is_none())
            {
                continue;
            }
            if let Some(code) =
                source.validation_code(candidate.code, &format!("{}code", candidate.path))?
            {
                if self.members.contains(&(idx, code)) {
                    return Ok((vec![], vec![], true));
                }
            }
        }
        Ok((vec![], vec![candidate.non_member(&self.url)], false))
    }

    fn filtered(&self) -> bool {
        self.definition["compose"]["include"]
            .as_array()
            .is_some_and(|groups| groups.iter().any(|g| g.get("filter").is_some()))
    }

    fn check_alternate(
        &self,
        candidate: &Candidate<'_>,
        lenient: bool,
    ) -> Result<Vec<Value>, FhirError> {
        let system = candidate.system;
        let resource = composition::resolve_resource(
            &self.resources,
            "CodeSystem",
            system,
            candidate.version,
        )?;
        let index = self
            .resources
            .iter()
            .position(|r| std::ptr::eq(*r, resource))
            .ok_or_else(invalid)?;
        let source = self.alternatives[index]
            .get_or_init(|| System::new(resource).ok())
            .as_ref()
            .ok_or_else(invalid)?;
        let code = candidate.code;
        let Some(key) = source.canonical_code(code) else {
            let (id, suffix) = match source.version {
                Some(v) => ("Unknown_Code_in_Version", format!(" version '{v}'")),
                None => ("Unknown_Code_in_System", String::new()),
            };
            return Ok(vec![issue(
                "error",
                "code-invalid",
                "invalid-code",
                id,
                &format!("{}code", candidate.path),
                format!("Unknown code '{code}' in the CodeSystem '{system}'{suffix}"),
            )]);
        };
        let Some(given) = candidate.display else {
            return Ok(vec![]);
        };
        let concept = source.concepts[key];
        let lang = self.display_language.as_deref();
        let chosen = source.display(concept, lang).ok_or_else(invalid)?;
        Ok(source
            .display_issue(concept, chosen, given, lang, lenient, &candidate.path)
            .into_iter()
            .collect())
    }

    fn check(
        &self,
        candidate: &Candidate<'_>,
        allow_abstract: bool,
        lenient: bool,
        active_only: bool,
    ) -> Result<(Vec<Value>, Vec<Value>, bool), FhirError> {
        let code = candidate.code;
        let display_input = candidate.display;
        let language = self.display_language.as_deref();
        let code_path = format!("{}code", candidate.path);
        let mut matching = self.systems.iter().enumerate().filter(|(_, s)| {
            s.system == candidate.system && (!s.explicit_only || candidate.version == s.version)
        });
        let Some((first, _)) = matching.next() else {
            let (parts, mut issues, valid) = self.outside_system(candidate);
            if candidate.path.starts_with("CodeableConcept.")
                && self
                    .resources
                    .iter()
                    .any(|r| r["resourceType"] == "CodeSystem" && r["url"] == candidate.system)
            {
                issues.extend(self.check_alternate(candidate, lenient)?);
            }
            return Ok((parts, issues, valid));
        };
        let mut idx = first;
        let rank = |i: usize| {
            let s = &self.systems[i];
            let code = s.canonical_code(code).unwrap_or(code);
            let known = s.concepts.get(code);
            (
                candidate.version.is_some() && s.version == candidate.version,
                self.members.contains(&(i, code)),
                known.is_some(),
                display_input.is_some_and(|given| {
                    known.is_some_and(|c| s.display(c, language).is_some_and(|(d, _)| d == given))
                }),
                s.version.and_then(composition::numeric_version),
            )
        };
        for (i, _) in matching {
            match rank(i).cmp(&rank(idx)) {
                std::cmp::Ordering::Greater => idx = i,
                std::cmp::Ordering::Equal => {
                    return Err(FhirError::invalid("ambiguous coding version"))
                }
                _ => (),
            }
        }
        let source = &self.systems[idx];
        let system = source.system;
        let submitted = code;
        let code = source
            .validation_code(submitted, &code_path)?
            .unwrap_or(submitted);
        let mut valid = self.members.contains(&(idx, code));
        let mut parts = vec![
            json!({"name":"code","valueCode":submitted}),
            json!({"name":"system","valueUri":system}),
        ];
        if let Some(version) = source.version {
            parts.push(json!({"name":"version","valueString":version}));
        }
        let mut issues = Vec::new();
        let rejected_inactive = (active_only || self.definition["compose"]["inactive"] == false)
            && source.concepts.get(code).is_some_and(|c| inactive(c));
        if rejected_inactive {
            valid = false;
            issues.push(issue(
                "error",
                "business-rule",
                "code-rule",
                "STATUS_CODE_WARNING_CODE",
                &code_path,
                format!("The concept '{code}' is valid but is not active"),
            ));
        }
        if submitted != code {
            parts.push(json!({"name":"normalized-code","valueCode":code}));
            let id = canonical(source.source)?;
            issues.push(issue("information","business-rule","code-rule","CODE_CASE_DIFFERENCE",&code_path,
                format!("The code '{submitted}' differs from the correct code '{code}' by case. Although the code system '{id}' is case insensitive, implementers are strongly encouraged to use the correct case anyway")));
        }
        if valid && !allow_abstract && source.is_abstract(source.concepts[code]) {
            valid = false;
            issues.push(issue(
                "error",
                "business-rule",
                "code-rule",
                "ABSTRACT_CODE_NOT_ALLOWED",
                &code_path,
                format!("Code '{system}#{code}' is abstract, and not allowed in this context"),
            ));
        }
        if !valid {
            issues.push(candidate.non_member(&self.url));
        }
        if let Some(provided) = candidate.version.filter(|v| Some(*v) != source.version) {
            valid = false;
            if !self.resources.iter().any(|r| {
                r["resourceType"] == "CodeSystem" && r["url"] == system && r["version"] == provided
            }) {
                issues.push(issue(
                    "error",
                    "not-found",
                    "not-found",
                    "UNKNOWN_CODESYSTEM_VERSION",
                    &format!("{}system", candidate.path),
                    unknown_version(
                        &self.resources,
                        system,
                        provided,
                        "the code cannot be validated",
                    ),
                ));
                parts.push(json!({"name":"x-caused-by-unknown-system","valueCanonical":format!("{system}|{provided}")}));
            }
            let selected = source.version.ok_or_else(invalid)?;
            let (id, description) = match &source.version_origin {
                Some((_, v)) if v.is_empty() => (
                    "VALUESET_VALUE_MISMATCH_DEFAULT",
                    format!("'{selected}' for the versionless include"),
                ),
                Some((original, v)) => (
                    "VALUESET_VALUE_MISMATCH_CHANGED",
                    format!("'{v}' resulting from the version '{original}'"),
                ),
                None => ("VALUESET_VALUE_MISMATCH", format!("'{selected}'")),
            };
            // An unpinned definition did not mandate the resolved version.
            // The missing definition itself is still an error.
            let severity = if id == "VALUESET_VALUE_MISMATCH_DEFAULT"
                && issues.iter().any(|i| i["code"] == "not-found")
            {
                "warning"
            } else {
                "error"
            };
            issues.push(issue(severity,"invalid","vs-invalid",id,&format!("{}version",candidate.path),format!("The code system '{system}' version {description} in the ValueSet include is different to the one in the value ('{provided}')")));
        }
        if let Some(required) = &source.failed_check {
            valid = false;
            issues.push(issue(
                "error",
                "exception",
                "version-error",
                "VALUESET_VERSION_CHECK",
                &format!("{}version", candidate.path),
                version_check(system, source.version.ok_or_else(invalid)?, required),
            ));
        }
        if let Some(c) = source.concepts.get(code) {
            if let Some(chosen) = source.display(c, language) {
                let display = chosen.0;
                parts.push(json!({"name":"display","valueString":display}));
                if let Some(given) = display_input {
                    if let Some(problem) =
                        source.display_issue(c, chosen, given, language, lenient, &candidate.path)
                    {
                        valid &= problem["severity"] != "error";
                        issues.push(problem);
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
            if let Some(
                status @ ("active" | "inactive" | "deprecated" | "retired" | "withdrawn" | "draft"
                | "experimental"),
            ) = status
            {
                parts.push(json!({"name":"status","valueCode":status}));
            }
            if inactive(c) {
                parts.push(json!({"name":"inactive","valueBoolean":true}));
                let description = match status {
                    Some(s) if s != "inactive" => format!("a status of {s} and inactive"),
                    _ => "a status of inactive".to_owned(),
                };
                let warning = issue(
                    "warning",
                    "business-rule",
                    "code-comment",
                    "INACTIVE_CONCEPT_FOUND",
                    "Coding",
                    format!(
                        "The concept '{code}' has {description} and its use should be reviewed"
                    ),
                );
                issues.insert(0, warning);
            }
        } else if let Some(v) = source.version {
            issues.push(issue(
                "error",
                "code-invalid",
                "invalid-code",
                "Unknown_Code_in_Version",
                &code_path,
                format!("Unknown code '{code}' in the CodeSystem '{system}' version '{v}'"),
            ));
        } else {
            issues.push(issue(
                "error",
                "code-invalid",
                "invalid-code",
                "Unknown_Code_in_System",
                &code_path,
                format!("Unknown code '{code}' in the CodeSystem '{system}'"),
            ));
        }
        if valid
            && (self
                .annotations
                .get(&(idx, code))
                .is_some_and(|entry| properties::deprecated(entry))
                || source.concepts[code]["property"]
                    .as_array()
                    .is_some_and(|ps| {
                        ps.iter()
                            .any(|p| p["code"] == "status" && p["valueCode"] == "deprecated")
                    }))
        {
            issues.push(issue("warning","business-rule","code-comment","CONCEPT_DEPRECATED_IN_VALUESET",&code_path,format!("The presence of the concept '{code}' in the system '{system}' in the value set {} is marked with a status of deprecated and its use should be reviewed",self.url)));
        }
        for resource in self.definitions.iter().copied().chain([source.source]) {
            if let Some(status) = resource_status(resource) {
                let kind = string(resource, "resourceType")?;
                let id = canonical(resource)?;
                issues.push(json!({"severity":"information","code":"business-rule","details":{"coding":[{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":"status-check"}],"text":format!("Reference to {status} {kind} {id}")}}));
            }
        }
        // OperationOutcome.location is deprecated in R4. Keep the legacy
        // single-definition path, but use expression alone for unresolved
        // codes, cross-version comparisons and abstract-code restrictions.
        if self.definition.get("contained").is_some()
            || self.definition["compose"]["include"]
                .as_array()
                .is_some_and(|groups| groups.iter().any(|g| g.get("extension").is_some()))
            || self.filtered() && !self.members.contains(&(idx, code))
            || !source.concepts.contains_key(code)
            || !allow_abstract
            || self
                .systems
                .iter()
                .any(|s| s.system == system && !s.explicit_only && s.version != source.version)
        {
            for i in &mut issues {
                i.as_object_mut().unwrap().remove("location");
            }
        }
        Ok((parts, issues, valid))
    }

    fn outside_system(&self, candidate: &Candidate<'_>) -> (Vec<Value>, Vec<Value>, bool) {
        let system = candidate.system;
        let path = format!("{}system", candidate.path);
        let mut parts = vec![
            json!({"name":"code","valueCode":candidate.code}),
            json!({"name":"system","valueUri":system}),
        ];
        let mut issues = vec![candidate.non_member(&self.url)];
        let known = |kind: &str| {
            self.resources
                .iter()
                .any(|r| r["resourceType"] == kind && r["url"] == system)
        };
        if !known("CodeSystem") {
            if known("ValueSet") {
                issues.push(issue(
                    "error",
                    "invalid",
                    "invalid-data",
                    "Terminology_TX_System_ValueSet2",
                    &path,
                    format!("The Coding references a value set, not a code system ('{system}')"),
                ));
            } else {
                let relative = url::Url::parse(system).is_err();
                if relative {
                    issues.push(issue(
                        "error",
                        "invalid",
                        "invalid-data",
                        "Terminology_TX_System_Relative",
                        &path,
                        "Coding.system must be an absolute reference, not a local reference".into(),
                    ));
                }
                let (id, text) = if let Some(v) = candidate.version {
                    ("UNKNOWN_CODESYSTEM_VERSION_NONE",format!("A definition for CodeSystem '{system}' version '{v}' could not be found, so the code cannot be validated. No versions of this code system are known"))
                } else {
                    let label = if relative {
                        format!("'{system}'")
                    } else {
                        system.to_string()
                    };
                    ("UNKNOWN_CODESYSTEM",format!("A definition for CodeSystem {label} could not be found, so the code cannot be validated"))
                };
                issues.push(issue("error", "not-found", "not-found", id, &path, text));
                parts.push(json!({"name":"x-unknown-system","valueCanonical":system}));
            }
        }
        if self.filtered() {
            for i in &mut issues {
                i.as_object_mut().unwrap().remove("location");
            }
        }
        (parts, issues, false)
    }

    pub(super) fn expand(&self, params: &[(String, String)]) -> Result<Value, FhirError> {
        if let Some((key, _)) = params.iter().find(|(key, _)| {
            !matches!(
                key.as_str(),
                "url"
                    | "default-valueset-version"
                    | "system-version"
                    | "check-system-version"
                    | "force-system-version"
                    | "valueSetVersion"
                    | "displayLanguage"
                    | "designation"
                    | "filter"
                    | "activeOnly"
                    | "excludeNested"
                    | "count"
                    | "offset"
                    | "includeDefinition"
                    | "useSupplement"
                    | "property"
                    | "includeDesignations"
            )
        }) {
            return Err(FhirError::invalid(format!(
                "unsupported transient expansion parameter `{key}`"
            )));
        }
        let (count, offset, designations, _) = pagination(params)?;
        let unpaged = param(params, "count").is_none() && param(params, "offset").is_none();
        let count = if unpaged { MAX_EXPANSION_COUNT } else { count };
        let tags = params_all(params, "designation");
        let designations = designations || !tags.is_empty();
        let language = self.display_language.as_deref();
        if tags.len() > 64 {
            return Err(FhirError::invalid("too many designation selectors"));
        }
        let active = flag(params, "activeOnly");
        let filter = param(params, "filter").map(str::trim);
        if filter.is_some_and(|f| f.is_empty() || f.len() > 256) {
            return Err(FhirError::invalid(
                "expected a non-empty expansion filter of at most 256 bytes",
            ));
        }
        let needle = filter.map(str::to_lowercase);
        let mut requested = params_all(params, "property");
        let status_requested = requested.iter().any(|r| r == "status");
        self.add_intrinsic_properties(&mut requested, active)?;
        let properties = self.expansion_properties(&requested)?;
        let inline = !self
            .resources
            .iter()
            .any(|r| std::ptr::eq(*r, self.definition));
        let includes = self.definition["compose"]["include"]
            .as_array()
            .ok_or_else(invalid)?;
        let nested = match includes.as_slice() {
            [group] if group.get("concept").is_none() && group.get("valueSet").is_none() => {
                let subtree = group["filter"]
                    .as_array()
                    .is_some_and(|filters| filters.iter().any(|f| f["op"] == "is-a"));
                param(params, "excludeNested").map_or(inline || subtree, |v| v == "false")
            }
            _ => false,
        };
        // A forced pin can collapse a mixed-version definition onto one
        // release. Still identify the release used for each returned member.
        let mut versions = HashMap::new();
        let mut mixed = HashSet::new();
        for group in includes {
            if let (Some(uri), Some(version)) =
                (group["system"].as_str(), group["version"].as_str())
            {
                if versions.insert(uri, version).is_some_and(|v| v != version) {
                    mixed.insert(uri);
                }
            }
        }
        let mut total = 0;
        let mut contains = Vec::new();
        for &(idx, code) in &self.order {
            let source = &self.systems[idx];
            let c = source.concepts[code];
            let retired = inactive(c);
            if active && retired {
                continue;
            }
            if let Some(query) = &needle {
                let matches = |text: &str| text.to_lowercase().contains(query);
                if !matches(code)
                    && !c["display"].as_str().is_some_and(matches)
                    && !source
                        .values(c, "designation")
                        .any(|d| d["value"].as_str().is_some_and(matches))
                {
                    continue;
                }
            }
            total += 1;
            if unpaged && total > MAX_EXPANSION_COUNT {
                let mut error=FhirError::too_costly(format!("The value set '{}' expansion has too many codes to produce (>{MAX_EXPANSION_COUNT}). Supply count and offset to page the expansion.",self.url));
                error.terminology = Some(("too-costly", "VALUESET_TOO_COSTLY"));
                return Err(error);
            }
            if total <= offset || contains.len() >= count {
                continue;
            }
            let mut item = json!({"system":source.system,"code":code});
            let annotation = self.annotations.get(&(idx, code)).copied();
            let mut extensions = properties::member_extensions(source, c, annotation)?;
            if mixed.contains(source.system)
                || self
                    .systems
                    .iter()
                    .any(|s| s.system == source.system && s.version != source.version)
            {
                item["version"] = json!(source.version.ok_or_else(invalid)?);
            }
            let chosen = source.display(c, language);
            if let Some((display, _)) = chosen {
                item["display"] = json!(display);
            }
            if retired {
                item["inactive"] = json!(true);
            }
            if source.is_abstract(c) {
                item["abstract"] = json!(true);
            }
            if !requested.is_empty() {
                if properties.contains_key("definition") && c.get("definition").is_some() {
                    extensions.push(properties::value(
                        "definition",
                        "valueString",
                        &json!(string(c, "definition")?),
                    ));
                }
                for property in source.values(c, "property") {
                    let key = string(property, "code")?;
                    if key == "status" && !status_requested && !properties::report_status(property)
                    {
                        continue;
                    }
                    if !requested.iter().any(|r| r == key) {
                        continue;
                    }
                    let field = match properties[key].1 {
                        "boolean" if property["valueBoolean"].is_boolean() => "valueBoolean",
                        "integer"
                            if property["valueInteger"]
                                .as_i64()
                                .is_some_and(|i| i32::try_from(i).is_ok()) =>
                        {
                            "valueInteger"
                        }
                        "decimal" if property["valueDecimal"].is_number() => "valueDecimal",
                        "code" if valid_fhir_code(string(property, "valueCode")?) => "valueCode",
                        "string" => {
                            string(property, "valueString")?;
                            "valueString"
                        }
                        _ => return Err(invalid()),
                    };
                    if !only(property, &["code", field]) {
                        return Err(invalid());
                    }
                    extensions.push(properties::value(key, field, &property[field]));
                }
            }
            if !extensions.is_empty() {
                item["extension"] = Value::Array(extensions);
            }
            if designations {
                let mut selected = source.designations(c, chosen, &tags);
                if let Some(entry) = annotation {
                    for d in entry["designation"].as_array().into_iter().flatten() {
                        let lang = d["language"].as_str().unwrap_or(source.language);
                        if tags.is_empty()
                            || tags
                                .iter()
                                .any(|tag| tag == "*" || language_matches(tag, lang))
                        {
                            let mut clean = json!({"language":lang,"value":d["value"]});
                            let ids:Vec<_>=d["extension"].as_array().into_iter().flatten().filter(|e|e["url"]=="http://hl7.org/fhir/StructureDefinition/coding-sctdescid").collect();
                            if !ids.is_empty() {
                                clean["extension"] = json!(ids);
                            }
                            if !selected.contains(&clean) {
                                selected.push(clean);
                            }
                        }
                    }
                }
                if !selected.is_empty() {
                    item["designation"] = Value::Array(selected);
                }
            }
            contains.push(item);
        }
        // Don't reflect user-supplied narrative, contained resources or extensions.
        let mut result = json!({"resourceType":"ValueSet","status":"unknown"});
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
        let declarations: Vec<_> = self.definition["extension"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| {
                (e["url"] == "http://hl7.org/fhir/StructureDefinition/valueset-supplement"
                    && e["valueCanonical"]
                        .as_str()
                        .is_some_and(|v| v.contains('|')))
                    || (only(e, &["url", "valueString"])
                        && e["valueString"].is_string()
                        && e["url"].as_str().is_some_and(|u| {
                            valid_fhir_uri(u)
                                && !u.starts_with("http://hl7.org/fhir/StructureDefinition/")
                        }))
            })
            .collect();
        if !declarations.is_empty() {
            result["extension"] = json!(declarations);
        }
        let mut controls = vec![];
        if let Some(text) = filter {
            controls.push(json!({"name":"filter","valueString":text}));
        }
        // Report the requested page size separately from the server-side cap.
        for (name, value) in [
            ("count", pagination_usize(params, "count", count)?),
            ("offset", offset),
        ] {
            if param(params, name).is_some() {
                controls.push(json!({"name":name,"valueInteger":value}));
            }
        }
        for imported in self.definitions.iter().skip(1) {
            if !self.resources.iter().any(|r| std::ptr::eq(*r, *imported))
                && !core_r4::is_core(imported)
            {
                continue;
            }
            controls.push(json!({"name":"used-valueset","valueUri":canonical(imported)?}));
        }
        for r in self
            .definitions
            .iter()
            .copied()
            .chain(self.systems.iter().map(|s| s.source))
        {
            if let Some(status) = resource_status(r) {
                // The returned ValueSet already carries its publication status.
                if status == "draft" && std::ptr::eq(r, self.definition) {
                    continue;
                }
                controls.push(json!({"name":format!("warning-{status}"),"valueUri":canonical(r)?}));
            }
        }
        if self.versions_match {
            controls.push(json!({"name":"versionsMatch","valueBoolean":true}));
        }
        for (name, canonical) in &self.applied {
            controls.push(json!({"name":name,"valueUri":canonical}));
        }
        for source in &self.systems {
            let used = source
                .version
                .map(|v| format!("{}|{v}", source.system))
                .unwrap_or_else(|| source.system.to_owned());
            controls.push(json!({"name":"used-codesystem","valueUri":used}));
            if source.source["content"] == "fragment" {
                controls.push(json!({"name":"used-fragment","valueUri":used}));
            }
            if let Some(s) = source.supplement {
                controls.push(json!({"name":"used-supplement","valueUri":canonical(s)?}));
            }
        }
        if let Some(language) = language {
            controls.push(json!({"name":"displayLanguage","valueCode":language}));
        }
        for tag in &tags {
            controls.push(json!({"name":"designation","valueString":tag}));
        }
        for key in [
            "activeOnly",
            "includeDesignations",
            "excludeNested",
            "includeDefinition",
        ] {
            if param(params, key).is_some() {
                controls.push(json!({"name":key,"valueBoolean":flag(params,key)}));
            }
        }
        let identifier = super::expansion::identifier(&(
            "sct-expansion-v6",
            &needle,
            nested,
            &requested,
            self.definition,
            self.systems
                .iter()
                .map(|s| (s.source, s.supplement))
                .collect::<Vec<_>>(),
            &self.order,
            language,
            tags,
            active,
            designations,
        ))?;
        result["expansion"] = json!({
            "identifier": identifier,
            "timestamp": crate::dates::timestamp(),
            "total": total,
            "parameter": controls,
        });
        if !unpaged {
            result["expansion"]["offset"] = json!(offset);
        }
        let mut extensions: Vec<_> = requested
            .iter()
            .map(|k| properties::declaration(k, properties[k.as_str()].0))
            .collect();
        if let Some(fragment) = self
            .systems
            .iter()
            .find(|s| s.source["content"] == "fragment")
        {
            extensions.push(json!({"url":"http://hl7.org/fhir/StructureDefinition/valueset-unclosed","valueBoolean":true}));
            extensions.push(json!({"url":"http://hl7.org/fhir/StructureDefinition/valueset-unclosed-reason","valueString":format!("This extension is based on a fragment of the code system {}",fragment.system)}));
        }
        if !extensions.is_empty() {
            result["expansion"]["extension"] = Value::Array(extensions);
        }
        if nested && !contains.is_empty() {
            // Build bottom up, promoting children when their parent is filtered
            // out or outside the page. Never reintroduce an excluded concept.
            let source = &self.systems[0];
            let mut page = HashMap::new();
            let mut roots = vec![];
            for mut entry in contains.into_iter().rev() {
                let code = string(&entry, "code")?.to_owned();
                let mut children = vec![];
                for child in source.concepts[code.as_str()]["concept"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if let Some(item) = page.remove(string(child, "code")?) {
                        children.push(item);
                    }
                }
                if !children.is_empty() {
                    entry["contains"] = Value::Array(children);
                }
                roots.push(code.clone());
                page.insert(code, entry);
            }
            contains = roots
                .into_iter()
                .rev()
                .filter_map(|code| page.remove(&code))
                .collect();
        }
        if !contains.is_empty() {
            result["expansion"]["contains"] = Value::Array(contains);
        }
        Ok(result)
    }

    fn expansion_properties(
        &self,
        requested: &[String],
    ) -> Result<HashMap<&str, (&str, &str)>, FhirError> {
        let mut selected = HashMap::new();
        for key in requested {
            if let Some((code, uri, kind)) = properties::standard(key) {
                selected.insert(code, (uri, kind));
            }
        }
        for system in &self.systems {
            for p in std::iter::once(system.source)
                .chain(system.supplement)
                .flat_map(|s| s["property"].as_array().into_iter().flatten())
            {
                let key = string(p, "code")?;
                if !requested.iter().any(|r| r == key) {
                    continue;
                }
                let uri = string(p, "uri")?;
                let kind = string(p, "type")?;
                if !valid_fhir_uri(uri)
                    || !matches!(kind, "code" | "string" | "boolean" | "integer" | "decimal")
                    || selected
                        .insert(key, (uri, kind))
                        .is_some_and(|old| old != (uri, kind))
                {
                    return Err(invalid());
                }
            }
        }
        if selected.len() != requested.len() {
            return Err(FhirError::invalid("unknown or repeated expansion property"));
        }
        Ok(selected)
    }
}

fn version_check(system: &str, selected: &str, required: &str) -> String {
    format!("The version '{selected}' is not allowed for system '{system}': required to be '{required}' by a version-check parameter")
}

fn unknown_version(resources: &[&Value], system: &str, version: &str, reason: &str) -> String {
    let mut versions: Vec<_> = resources
        .iter()
        .filter(|r| {
            r["resourceType"] == "CodeSystem" && r["url"] == system && r["status"] == "active"
        })
        .filter_map(|r| r["version"].as_str())
        .collect();
    versions.sort_unstable();
    let mut message=format!("A definition for CodeSystem '{system}' version '{version}' could not be found, so {reason}.");
    if !versions.is_empty() && versions.iter().map(|s| s.len()).sum::<usize>() <= 4096 {
        message.push_str(" Valid versions: ");
        message.push_str(&versions.join(" or "));
    }
    message
}

struct Candidate<'a> {
    system: &'a str,
    code: &'a str,
    version: Option<&'a str>,
    display: Option<&'a str>,
    path: String,
}

impl Candidate<'_> {
    fn non_member(&self, url: &str) -> Value {
        let cc = self.path.starts_with("CodeableConcept");
        let label = self
            .display
            .map(|s| format!(" ('{s}')"))
            .unwrap_or_default();
        let version = self.version.map(|v| format!("|{v}")).unwrap_or_default();
        issue(
            if cc { "information" } else { "error" },
            "code-invalid",
            if cc {
                "this-code-not-in-vs"
            } else {
                "not-in-vs"
            },
            "None_of_the_provided_codes_are_in_the_value_set_one",
            &format!("{}code", self.path),
            format!(
                "The provided code '{}{version}#{}{label}' was not found in the value set '{url}'",
                self.system, self.code
            ),
        )
    }
}

/// A code can have a known display in the installed release but fail the
/// supplied constraint. Report the display independently of membership.
pub(super) fn outside_constraint(
    url: &str,
    code: &str,
    given: Option<&str>,
    preferred: Option<&str>,
) -> Value {
    let coding = Candidate {
        system: fhir::SNOMED_SYSTEM,
        code,
        display: given,
        version: None,
        path: String::new(),
    };
    let mut issue = coding.non_member(url);
    issue.as_object_mut().unwrap().remove("location");
    // validate_any checks the first part when considering another coding.
    let mut parts = vec![json!({"name":"result","valueBoolean":false})];
    if let Some(display) = preferred {
        parts.push(json!({"name":"display","valueString":display}));
    }
    parts.push(json!({"name":"message","valueString":issue["details"]["text"]}));
    parts.push(
        json!({"name":"issues","resource":{"resourceType":"OperationOutcome","issue":[issue]}}),
    );
    fhir::parameters(parts)
}

fn validation_result(mut parts: Vec<Value>, issues: Vec<Value>, valid: bool) -> Value {
    if !issues.is_empty() {
        let messages = issues
            .iter()
            .filter(|i| {
                let kind = &i["details"]["coding"][0]["code"];
                i["extension"][0]["valueString"] != "CONCEPT_DEPRECATED_IN_VALUESET"
                    && i["extension"][0]["valueString"] != "INACTIVE_DISPLAY_FOUND"
                    && (i["severity"] != "information" || *kind == "invalid-display")
                    && !(i["severity"] == "warning" && *kind == "vs-invalid")
            })
            .filter_map(|i| i["details"]["text"].as_str())
            .collect::<Vec<_>>()
            .join("; ");
        if !messages.is_empty() {
            parts.push(json!({"name":"message","valueString":messages}));
        }
        parts.push(
            json!({"name":"issues","resource":{"resourceType":"OperationOutcome","issue":issues}}),
        );
    }
    parts.push(json!({"name":"result","valueBoolean":valid}));
    fhir::parameters(parts)
}

fn boolean_property(c: &Value, key: &str) -> Option<bool> {
    c["property"]
        .as_array()?
        .iter()
        .find(|p| p["code"] == key)?["valueBoolean"]
        .as_bool()
}

fn canonical(r: &Value) -> Result<String, FhirError> {
    let url = string(r, "url")?;
    Ok(r["version"]
        .as_str()
        .map_or_else(|| url.to_owned(), |v| format!("{url}|{v}")))
}

fn resource_status(r: &Value) -> Option<&'static str> {
    for ext in r["extension"].as_array().into_iter().flatten() {
        if ext["url"]
            == "http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status"
        {
            match ext["valueCode"].as_str() {
                Some("withdrawn") => return Some("withdrawn"),
                Some("deprecated") => return Some("deprecated"),
                _ => (),
            }
        }
    }
    if r["status"] == "draft" {
        Some("draft")
    } else if r["experimental"] == true {
        Some("experimental")
    } else {
        None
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
