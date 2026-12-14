// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 wire representation from the HL7 4.0/5.0 ValueSet converter. Neither
//! expansion.property nor contains.property is a native R4 JSON field.
use super::*;

pub(in crate::commands::serve) fn declaration(code: &str, uri: &str) -> Value {
    json!({"url":"http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property",
        "extension":[{"url":"code","valueCode":code},{"url":"uri","valueUri":uri}]})
}

pub(in crate::commands::serve) fn value(code: &str, field: &str, v: &Value) -> Value {
    json!({"url":"http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.contains.property",
        "extension":[{"url":"code","valueCode":code},{"url":"value",(field):v}]})
}

pub(super) fn standard(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match code {
        "definition" => (
            "definition",
            "http://hl7.org/fhir/concept-properties#definition",
            "string",
        ),
        "label" => (
            "label",
            "http://hl7.org/fhir/concept-properties#label",
            "string",
        ),
        "order" => (
            "order",
            "http://hl7.org/fhir/concept-properties#order",
            "decimal",
        ),
        "weight" => (
            "weight",
            "http://hl7.org/fhir/concept-properties#itemWeight",
            "decimal",
        ),
        "status" => (
            "status",
            "http://hl7.org/fhir/concept-properties#status",
            "code",
        ),
        _ => return None,
    })
}

fn extension(ext: &Value) -> Result<Option<(&'static str, &'static str, &Value)>, FhirError> {
    let (key, field, out) = match ext["url"].as_str() {
        Some(
            "http://hl7.org/fhir/StructureDefinition/codesystem-conceptOrder"
            | "http://hl7.org/fhir/StructureDefinition/valueset-conceptOrder",
        ) => ("order", "valueInteger", "valueDecimal"),
        Some(
            "http://hl7.org/fhir/StructureDefinition/codesystem-label"
            | "http://hl7.org/fhir/StructureDefinition/valueset-label",
        ) => ("label", "valueString", "valueString"),
        Some("http://hl7.org/fhir/StructureDefinition/itemWeight") => {
            ("weight", "valueDecimal", "valueDecimal")
        }
        Some("http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status") => {
            ("status", "valueCode", "valueCode")
        }
        _ => return Ok(None),
    };
    let valid = match field {
        "valueInteger" => ext[field]
            .as_i64()
            .is_some_and(|i| i32::try_from(i).is_ok()),
        "valueDecimal" => ext[field].is_number(),
        "valueCode" => valid_fhir_code(string(ext, field)?),
        _ => string(ext, field).is_ok(),
    };
    if !valid || !only(ext, &["url", field]) {
        return Err(invalid());
    }
    Ok(Some((key, out, &ext[field])))
}

const PREFIX: &str = "http://hl7.org/fhir/StructureDefinition/";
fn kind(e: &Value) -> Option<&str> {
    e["url"].as_str()?.strip_prefix(PREFIX)
}

pub(super) fn deprecated(entry: &Value) -> bool {
    entry["extension"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|e| {
            matches!(
                kind(e),
                Some("valueset-deprecated" | "structuredefinition-standards-status")
            )
        })
}

pub(super) fn check_annotation(entry: &Value) -> Result<(), FhirError> {
    for field in ["extension", "designation"] {
        if entry.get(field).is_some_and(|v| !v.is_array()) {
            return Err(invalid());
        }
    }
    for d in entry["designation"].as_array().into_iter().flatten() {
        if !only(d, &["value", "language", "extension"]) {
            return Err(invalid());
        }
        language_tag(string(d, "language")?)?;
        string(d, "value")?;
        if let Some(extensions) = d.get("extension") {
            for e in extensions.as_array().ok_or_else(invalid)? {
                if kind(e) == Some("coding-sctdescid") {
                    if !only(e, &["url", "valueId"])
                        || !string(e, "valueId")?.bytes().all(|b| b.is_ascii_digit())
                    {
                        return Err(invalid());
                    }
                } else if kind(e).is_some() || !only(e, &["url", "valueString"]) {
                    return Err(invalid());
                }
            }
        }
    }
    for e in entry["extension"].as_array().into_iter().flatten() {
        let valid = match kind(e) {
            Some("valueset-conceptOrder" | "valueset-label" | "itemWeight") => {
                extension(e)?.is_some()
            }
            Some("valueset-deprecated") => {
                (only(e, &["url", "valueBoolean"]) && e["valueBoolean"] == true)
                    || (only(e, &["url", "valueCode"]) && e["valueCode"] == "true")
            }
            Some("structuredefinition-standards-status") => {
                only(e, &["url", "valueCode"]) && e["valueCode"] == "deprecated"
            }
            Some("valueset-concept-definition" | "rendering-style" | "rendering-xhtml") | None => {
                valid_fhir_uri(string(e, "url")?)
                    && only(e, &["url", "valueString"])
                    && string(e, "valueString").is_ok()
            }
            _ => false,
        };
        if !valid {
            return Err(invalid());
        }
    }
    Ok(())
}

// ValueSet-specific properties override system defaults. Presentation strings
// remain JSON data; they are never interpolated into a narrative or HTML.
pub(super) fn member_extensions(
    source: &System<'_>,
    concept: &Value,
    annotation: Option<&Value>,
) -> Result<Vec<Value>, FhirError> {
    let mut output = Vec::new();
    let mut seen = HashSet::new();
    for e in annotation
        .into_iter()
        .flat_map(|a| a["extension"].as_array().into_iter().flatten())
        .chain(source.values(concept, "extension"))
    {
        match kind(e) {
            Some(
                "valueset-deprecated"
                | "valueset-concept-definition"
                | "structuredefinition-standards-status",
            ) if annotation.is_some_and(|a| {
                a["extension"]
                    .as_array()
                    .is_some_and(|items| items.contains(e))
            }) =>
            {
                output.push(e.clone())
            }
            Some("rendering-style" | "rendering-xhtml")
                if only(e, &["url", "valueString"]) && e["valueString"].is_string() =>
            {
                output.push(e.clone())
            }
            _ => {
                if let Some((code, field, v)) = extension(e)? {
                    if seen.insert(code) {
                        output.push(value(code, field, v));
                    }
                }
            }
        }
    }
    Ok(output)
}

impl Set<'_> {
    pub(super) fn add_intrinsic_properties(
        &self,
        requested: &mut Vec<String>,
        active_only: bool,
    ) -> Result<(), FhirError> {
        if requested.len() > 64 {
            return Err(invalid());
        }
        let mut intrinsic = std::collections::BTreeSet::new();
        for &(idx, code) in &self.order {
            let system = &self.systems[idx];
            let c = system.concepts[code];
            if active_only && inactive(c) {
                continue;
            }
            if system.values(c, "property").any(report_status) {
                intrinsic.insert("status");
            }
            for ext in system.values(c, "extension").chain(
                self.annotations
                    .get(&(idx, code))
                    .into_iter()
                    .flat_map(|a| a["extension"].as_array().into_iter().flatten())
                    .filter(|e| kind(e) != Some("structuredefinition-standards-status")),
            ) {
                if let Some((key, _, _)) = extension(ext)? {
                    intrinsic.insert(key);
                }
            }
        }
        for key in intrinsic {
            if !requested.iter().any(|k| k == key) {
                requested.push(key.to_owned());
            }
        }
        Ok(())
    }
}

pub(super) fn report_status(property: &Value) -> bool {
    property["code"] == "status"
        && matches!(
            property["valueCode"].as_str(),
            Some("retired" | "inactive" | "deprecated" | "withdrawn")
        )
}
