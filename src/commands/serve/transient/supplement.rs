// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Supplements add labels and scalar properties after membership resolution.
use super::*;

pub(super) fn apply<'a>(
    systems: &mut [System<'a>],
    definitions: &[&Value],
    resources: &[&'a Value],
    params: &[(String, String)],
) -> Result<(), FhirError> {
    let mut requested = params_all(params, "useSupplement");
    for vs in definitions {
        for ext in vs["extension"].as_array().into_iter().flatten() {
            if ext["url"] == "http://hl7.org/fhir/StructureDefinition/valueset-supplement" {
                if !only(ext, &["url", "valueCanonical"]) {
                    return Err(invalid());
                }
                requested.push(string(ext, "valueCanonical")?.to_owned());
            }
        }
    }
    if requested.len() > 64 {
        return Err(invalid());
    }
    for selector in requested {
        let mut candidates = resources.iter().copied().filter(|r| {
            r["resourceType"] == "CodeSystem"
                && r["content"] == "supplement"
                && (r["url"] == selector || canonical(r).is_ok_and(|c| c == selector))
        });
        let s = candidates.next().ok_or_else(|| {
            let mut error =
                FhirError::not_found(format!("Required supplement not found: {selector}"));
            error.terminology = Some(("not-found", "VALUESET_SUPPLEMENT_MISSING"));
            error
        })?;
        if candidates.next().is_some()
            || s["status"] != "active"
            || s.get("implicitRules").is_some()
            || s.get("modifierExtension").is_some()
        {
            return Err(invalid());
        }
        let target = string(s, "supplements")?;
        let mut bases = systems.iter_mut().filter(|base| {
            base.system == target || canonical(base.source).is_ok_and(|c| c == target)
        });
        let base = bases.next().ok_or_else(invalid)?;
        if bases.next().is_some()
            || s.get("caseSensitive")
                .is_some_and(|v| *v != base.source["caseSensitive"])
        {
            return Err(invalid());
        }
        if let Some(previous) = base.supplement {
            if std::ptr::eq(previous, s) {
                continue;
            }
            return Err(invalid());
        }
        base.attach(s)?;
    }
    Ok(())
}

fn entries<'a>(v: &'a Value, key: &str) -> Result<&'a [Value], FhirError> {
    match v.get(key) {
        None => Ok(&[]),
        Some(a) => a.as_array().map(Vec::as_slice).ok_or_else(invalid),
    }
}

impl<'a> System<'a> {
    fn attach(&mut self, s: &'a Value) -> Result<(), FhirError> {
        let mut keys = HashMap::new();
        for p in entries(s, "property")? {
            let key = string(p, "code")?;
            let kind = string(p, "type")?;
            if matches!(
                key,
                "status" | "inactive" | "notSelectable" | "parent" | "child" | "subsumedBy"
            ) || p.get("modifierExtension").is_some()
                || !valid_fhir_uri(string(p, "uri")?)
                || !matches!(kind, "code" | "string" | "boolean" | "integer" | "decimal")
                || keys.insert(key, kind).is_some()
            {
                return Err(invalid());
            }
        }
        if entries(self.source, "property")?
            .iter()
            .any(|p| p["code"].as_str().is_some_and(|key| keys.contains_key(key)))
            || self.concepts.values().any(|c| {
                c["property"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|p| p["code"].as_str().is_some_and(|key| keys.contains_key(key)))
            })
        {
            return Err(invalid());
        }
        for concept in entries(s, "concept")? {
            let code = self
                .canonical_code(string(concept, "code")?)
                .ok_or_else(invalid)?;
            if !only(concept, &["code", "designation", "property", "extension"])
                || !self.concepts.contains_key(code)
                || self.additions.insert(code, concept).is_some()
            {
                return Err(invalid());
            }
            for d in entries(concept, "designation")? {
                if !only(d, &["language", "value"]) {
                    return Err(invalid());
                }
                language_tag(string(d, "language")?)?;
                string(d, "value")?;
            }
            for p in entries(concept, "property")? {
                let field = match keys.get(string(p, "code")?).copied() {
                    Some("boolean") if p["valueBoolean"].is_boolean() => "valueBoolean",
                    Some("code") if valid_fhir_code(string(p, "valueCode")?) => "valueCode",
                    Some("string") => {
                        string(p, "valueString")?;
                        "valueString"
                    }
                    Some("integer")
                        if p["valueInteger"]
                            .as_i64()
                            .is_some_and(|i| i32::try_from(i).is_ok()) =>
                    {
                        "valueInteger"
                    }
                    Some("decimal") if p["valueDecimal"].is_number() => "valueDecimal",
                    _ => return Err(invalid()),
                };
                if !only(p, &["code", field]) {
                    return Err(invalid());
                }
            }
        }
        self.supplement = Some(s);
        Ok(())
    }

    pub(super) fn values<'b>(
        &self,
        concept: &'b Value,
        key: &'static str,
    ) -> impl Iterator<Item = &'b Value>
    where
        'a: 'b,
    {
        self.all_values(concept, key)
            .filter(move |v| key != "designation" || resource_status(v).is_none())
    }

    pub(super) fn all_values<'b>(
        &self,
        concept: &'b Value,
        key: &'static str,
    ) -> impl Iterator<Item = &'b Value>
    where
        'a: 'b,
    {
        let extra = concept["code"]
            .as_str()
            .and_then(|code| self.additions.get(code))
            .copied();
        std::iter::once(concept)
            .chain(extra)
            .flat_map(move |c| c[key].as_array().into_iter().flatten())
    }
}
