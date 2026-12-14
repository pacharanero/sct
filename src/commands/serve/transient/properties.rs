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
        Some("http://hl7.org/fhir/StructureDefinition/codesystem-conceptOrder") => {
            ("order", "valueInteger", "valueDecimal")
        }
        Some("http://hl7.org/fhir/StructureDefinition/codesystem-label") => {
            ("label", "valueString", "valueString")
        }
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

impl System<'_> {
    pub(super) fn extension_properties(
        &self,
        concept: &Value,
        output: &mut Vec<Value>,
    ) -> Result<(), FhirError> {
        for ext in self.values(concept, "extension") {
            if let Some((code, field, v)) = extension(ext)? {
                output.push(value(code, field, v));
            }
        }
        Ok(())
    }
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
            for ext in system.values(c, "extension") {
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
