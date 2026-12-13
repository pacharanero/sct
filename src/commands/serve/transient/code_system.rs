// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Direct, request-local CodeSystem operations. Never consult installed data.
use super::*;

pub(in crate::commands::serve) fn code_system(
    input: &OperationInput,
    op: OperationKind,
) -> Result<Value, FhirError> {
    let params = &input.params;
    validate_operation_values(op, params)?;
    let get = |k| param(params, k);
    let lookup = matches!(op, OperationKind::Lookup);
    if get("date").is_some()
        || input
            .subject
            .as_ref()
            .is_some_and(|v| v.get("coding").is_some())
    {
        return Err(invalid());
    }
    let uri = get(if lookup { "system" } else { "url" }).ok_or_else(invalid)?;
    let submitted = get("code").ok_or_else(invalid)?;
    let lang = get("displayLanguage").map(language_tag).transpose()?;
    let resources = input.resources.iter().collect::<Vec<_>>();
    composition::check_resources(&resources)?;
    let definition = composition::resolve_resource(&resources, "CodeSystem", uri, get("version"))?;
    if !lookup && definition["content"] == "supplement" && input.subject.is_some() {
        let id = canonical(definition)?;
        let problem = issue(
            "error",
            "invalid",
            "invalid-data",
            "CODESYSTEM_CS_NO_SUPPLEMENT",
            "Coding.system",
            format!(
                "CodeSystem {id} is a supplement, so can't be used as a value in Coding.system"
            ),
        );
        return Ok(validation_result(
            vec![
                json!({"name":"code","valueCode":submitted}),
                json!({"name":"system","valueUri":uri}),
                json!({"name":"x-caused-by-unknown-system","valueCanonical":uri}),
            ],
            vec![problem],
            false,
        ));
    }
    let mut source = System::new(definition)?;
    supplement::apply(std::slice::from_mut(&mut source), &[], &resources, params)?;
    let code = source.canonical_code(submitted);
    if lookup {
        let code = code.ok_or_else(|| {
            FhirError::not_found(format!("Unknown code '{submitted}' in '{uri}'"))
        })?;
        return source.lookup(code, lang, &params_all(params, "property"));
    }
    let mut parts = vec![
        json!({"name":"code","valueCode":submitted}),
        json!({"name":"system","valueUri":uri}),
    ];
    if let Some(v) = source.version {
        parts.push(json!({"name":"version","valueString":v}));
    }
    let mut issues = Vec::new();
    let prefix = if input.subject.is_some() {
        "Coding."
    } else {
        ""
    };
    let path = format!("{prefix}code");
    if let Some(code) = code {
        let c = source.concepts[code];
        if code != submitted {
            parts.push(json!({"name":"normalized-code","valueCode":code}));
        }
        if source.is_abstract(c) && get("abstract") == Some("false") {
            issues.push(issue(
                "error",
                "business-rule",
                "code-rule",
                "ABSTRACT_CODE_NOT_ALLOWED",
                &path,
                format!("Code '{uri}#{code}' is abstract, and not allowed in this context"),
            ));
        }
        if let Some(display) = source.display(c, lang) {
            parts.push(json!({"name":"display","valueString":display.0}));
            if let Some(given) = get("display") {
                if let Some(problem) = source.display_issue(c, display, given, lang, false, prefix)
                {
                    issues.push(problem);
                }
            }
        } else if get("display").is_some() {
            return Err(invalid());
        }
        if inactive(c) {
            parts.push(json!({"name":"inactive","valueBoolean":true}));
        }
        if resource_status(c) == Some("deprecated") {
            parts.push(json!({"name":"status","valueCode":"deprecated"}));
            issues.push(issue(
                "warning",
                "business-rule",
                "code-comment",
                "DEPRECATED_CONCEPT_FOUND",
                &path,
                format!("The concept '{code}' is deprecated and its use should be reviewed"),
            ));
        }
    } else {
        let (id, suffix) = match source.version {
            Some(v) => ("Unknown_Code_in_Version", format!(" version '{v}'")),
            None => ("Unknown_Code_in_System", String::new()),
        };
        issues.push(issue(
            "error",
            "code-invalid",
            "invalid-code",
            id,
            &path,
            format!("Unknown code '{submitted}' in the CodeSystem '{uri}'{suffix}"),
        ));
    }
    let valid = !issues.iter().any(|i| i["severity"] == "error");
    Ok(validation_result(parts, issues, valid))
}

impl System<'_> {
    fn lookup(
        &self,
        code: &str,
        language: Option<&str>,
        properties: &[String],
    ) -> Result<Value, FhirError> {
        if properties.len() > 64 {
            return Err(invalid());
        }
        let wanted =
            |key: &str| properties.is_empty() || properties.iter().any(|p| p == "*" || p == key);
        let c = self.concepts[code];
        let mut out = vec![
            json!({"name":"code","valueCode":code}),
            json!({"name":"system","valueUri":self.system}),
            json!({"name":"name","valueString":string(self.source,"name")?}),
            json!({"name":"abstract","valueBoolean":self.is_abstract(c)}),
        ];
        if let Some(v) = self.version {
            out.push(json!({"name":"version","valueString":v}));
        }
        if let Some((display, _)) = self.display(c, language) {
            out.push(json!({"name":"display","valueString":display}));
        }
        if c.get("definition").is_some() && wanted("definition") {
            out.push(json!({"name":"definition","valueString":string(c,"definition")?}));
        }
        if let Some(s) = self.supplement {
            out.push(json!({"name":"used-supplement","valueCanonical":canonical(s)?}));
        }
        if wanted("designation") {
            if let Some(primary) = c["display"].as_str() {
                out.push(json!({"name":"designation","part":[{"name":"language","valueCode":self.language},{"name":"use","valueCoding":{"system":"http://terminology.hl7.org/CodeSystem/hl7TermMaintInfra","code":"preferredForLanguage"}},{"name":"value","valueString":primary}]}));
            }
            let supplement = self.supplement.map(canonical).transpose()?;
            let base = c["designation"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| resource_status(d).is_none())
                .map(|d| (d, None));
            let extra = self
                .additions
                .get(code)
                .and_then(|a| a["designation"].as_array())
                .into_iter()
                .flatten()
                .map(|d| (d, supplement.as_deref()));
            for (d, origin) in base.chain(extra) {
                let mut parts = Vec::new();
                if let Some(tag) = d.get("language") {
                    parts.push(json!({"name":"language","valueCode":tag}));
                }
                if let Some(usage) = d.get("use") {
                    parts.push(json!({"name":"use","valueCoding":usage}));
                }
                if let Some(source) = origin {
                    parts.push(json!({"name":"source","valueCanonical":source}));
                }
                parts.push(json!({"name":"value","valueString":d["value"]}));
                out.push(json!({"name":"designation","part":parts}));
            }
        }
        if wanted("inactive") {
            out.push(json!({"name":"property","part":[{"name":"code","valueCode":"inactive"},{"name":"value","valueBoolean":inactive(c)}]}));
        }
        for p in self.values(c, "property") {
            let key = string(p, "code")?;
            if key == "inactive" || !wanted(key) {
                continue;
            }
            let field = match () {
                _ if p["valueBoolean"].is_boolean() => "valueBoolean",
                _ if p["valueCode"].is_string() && valid_fhir_code(string(p, "valueCode")?) => {
                    "valueCode"
                }
                _ if p["valueString"].is_string() => {
                    string(p, "valueString")?;
                    "valueString"
                }
                _ if p["valueInteger"]
                    .as_i64()
                    .is_some_and(|v| i32::try_from(v).is_ok()) =>
                {
                    "valueInteger"
                }
                _ if p["valueDecimal"].is_number() => "valueDecimal",
                _ => return Err(invalid()),
            };
            if !only(p, &["code", field]) {
                return Err(invalid());
            }
            out.push(json!({"name":"property","part":[{"name":"code","valueCode":key},{"name":"value",(field):p[field]}]}));
        }
        if !self.property_hierarchy
            && self
                .source
                .get("hierarchyMeaning")
                .is_none_or(|v| v == "is-a")
        {
            for parent in self.concepts.values() {
                for child in parent["concept"].as_array().into_iter().flatten() {
                    let (kind, other) = if child["code"] == code {
                        ("parent", *parent)
                    } else if parent["code"] == code {
                        ("child", child)
                    } else {
                        continue;
                    };
                    if wanted(kind) {
                        out.push(json!({"name":"property","part":[{"name":"code","valueCode":kind},{"name":"value","valueCode":other["code"]}]}));
                    }
                }
            }
        }
        Ok(fhir::parameters(out))
    }
}
