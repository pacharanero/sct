// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Closed R4 structural code lists. No network or installed clinical content.
//! https://hl7.org/fhir/R4/valueset-administrative-gender.html
//! https://hl7.org/fhir/R4/valueset-publication-status.html
use serde_json::{json, Value};
use std::sync::LazyLock;

static CORE: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let mut resources = Vec::new();
    for (name, codes) in [
        (
            "administrative-gender",
            ["male", "female", "other", "unknown"],
        ),
        (
            "publication-status",
            ["draft", "active", "retired", "unknown"],
        ),
    ] {
        let system = format!("http://hl7.org/fhir/{name}");
        let concepts=codes.map(|code| json!({"code":code,"display":format!("{}{}",code[..1].to_uppercase(),&code[1..])}));
        resources.push(json!({"resourceType":"CodeSystem","url":system,"version":"4.0.1","status":"active","caseSensitive":true,"content":"complete","language":"en","concept":concepts}));
        resources.push(json!({"resourceType":"ValueSet","url":format!("http://hl7.org/fhir/ValueSet/{name}"),"version":"4.0.1","status":"active","compose":{"include":[{"system":system,"version":"4.0.1"}]}}));
    }
    resources
});

pub(super) fn is_core(value: &Value) -> bool {
    CORE.iter().any(|r| std::ptr::eq(r, value))
}

pub(super) fn dependency(kind: &str, uri: &str, version: Option<&str>) -> Option<&'static Value> {
    CORE.iter().find(|v| {
        v["resourceType"] == kind
            && v["url"] == uri
            && version.is_none_or(|ver| v["version"] == ver)
    })
}
