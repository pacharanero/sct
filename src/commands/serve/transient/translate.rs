// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Explicit ConceptMap edges only. Reverse lookup reports the original edge,
//! retaining its direction and equivalence rather than assuming symmetry.
use super::*;

pub(in crate::commands::serve) fn translate(
    input: &OperationInput,
    registry: &ValueSetRegistry,
    headers: &HeaderMap,
) -> Result<Value, FhirError> {
    validate_operation_values(OperationKind::Translate, &input.params)?;
    let get = |key| param(&input.params, key);
    let invalid_map = || {
        FhirError::invalid(
            "expected one unambiguous, unconditional ConceptMap group for the requested systems",
        )
    };
    if input.params.iter().any(|(key, _)| {
        !matches!(
            key.as_str(),
            "sourceSystem"
                | "targetSystem"
                | "sourceCode"
                | "targetCode"
                | "url"
                | "conceptMapVersion"
        )
    }) {
        return Err(invalid_map());
    }
    let src = get("sourceSystem").ok_or_else(invalid_map)?;
    let dst = get("targetSystem").ok_or_else(invalid_map)?;
    let (code, reverse) = match (get("sourceCode"), get("targetCode")) {
        (Some(v), None) => (v, false),
        (None, Some(v)) => (v, true),
        _ => return Err(invalid_map()),
    };
    let mut resources = Vec::new();
    let mut found = None;
    for map in &input.resources {
        if map["resourceType"] != "ConceptMap" {
            resources.push(map);
            continue;
        }
        if get("url").is_some_and(|u| map["url"] != u)
            || get("conceptMapVersion").is_some_and(|v| map["version"] != v)
        {
            continue;
        }
        for group in map["group"].as_array().ok_or_else(invalid_map)? {
            if group["source"] == src
                && group["target"] == dst
                && found.replace((map, group)).is_some()
            {
                return Err(invalid_map());
            }
        }
    }
    let (map, group) = found.ok_or_else(invalid_map)?;
    if !matches!(map["status"].as_str(), Some("active" | "draft"))
        || [
            "implicitRules",
            "modifierExtension",
            "sourceCanonical",
            "targetCanonical",
        ]
        .iter()
        .any(|k| map.get(k).is_some())
        || !only(group, &["source", "target", "element", "unmapped"])
    {
        return Err(invalid_map());
    }
    let origin = canonical(map)?;
    if !valid_fhir_canonical(&origin) || string(map, "url")?.contains(['#', '|']) {
        return Err(invalid_map());
    }
    composition::check_resources(&resources)?;
    let system = |url| {
        composition::resolve_resource(&resources, "CodeSystem", url, None).and_then(System::new)
    };
    let source = system(src)?;
    let target = system(dst)?;
    let scope = |key| -> Result<Option<Set<'_>>, FhirError> {
        if map.get(key).is_none() {
            return Ok(None);
        }
        let params = vec![("url".to_owned(), string(map, key)?.to_owned())];
        Set::new(
            &params,
            &resources,
            registry,
            OperationKind::Expand,
            headers,
            None,
        )
        .map(Some)
    };
    let from = scope("sourceUri")?;
    let to = scope("targetUri")?;
    let code = if reverse {
        target.canonical_code(code)
    } else {
        source.canonical_code(code)
    }
    .ok_or_else(invalid_map)?;
    let mut matches = Vec::new();
    let mut edges = HashSet::new();
    for element in group["element"].as_array().ok_or_else(invalid_map)? {
        if !only(element, &["code", "display", "target"]) {
            return Err(invalid_map());
        }
        let source_code = source.canonical_code(string(element, "code")?);
        if !reverse && Some(code) != source_code {
            continue;
        }
        for link in element["target"].as_array().ok_or_else(invalid_map)? {
            if !only(link, &["code", "display", "equivalence", "comment"]) {
                return Err(invalid_map());
            }
            let relation = string(link, "equivalence")?;
            if matches!(relation, "disjoint" | "unmatched") {
                continue;
            }
            if !matches!(
                relation,
                "equivalent"
                    | "equal"
                    | "narrower"
                    | "wider"
                    | "relatedto"
                    | "subsumes"
                    | "specializes"
                    | "inexact"
            ) {
                return Err(invalid_map());
            }
            let target_code = target.canonical_code(string(link, "code")?);
            if reverse && Some(code) != target_code {
                continue;
            }
            // Only a positive, applicable edge needs both endpoint definitions.
            let source_code = source_code.ok_or_else(invalid_map)?;
            let target_code = target_code.ok_or_else(invalid_map)?;
            if !edges.insert((source_code, target_code))
                || !in_scope(&from, &source, source_code)
                || !in_scope(&to, &target, target_code)
            {
                return Err(invalid_map());
            }
            if matches.len() >= 100 {
                return Err(FhirError::too_costly("more than 100 translation matches"));
            }
            let mut parts = vec![
                json!({"name":"concept","valueCoding":{"system":dst,"code":target_code}}),
                json!({"name":"equivalence","valueCode":relation}),
                json!({"name":"originMap","valueCanonical":origin}),
            ];
            if reverse {
                parts
                    .push(json!({"name":"source","valueCoding":{"system":src,"code":source_code}}));
            }
            matches.push(json!({"name":"match","part":parts}));
        }
    }
    if matches.is_empty() && group.get("unmapped").is_some() {
        return Err(FhirError::invalid("unsupported ConceptMap fallback"));
    }
    matches.push(json!({"name":"result","valueBoolean":!matches.is_empty()}));
    Ok(fhir::parameters(matches))
}

fn in_scope(scope: &Option<Set<'_>>, system: &System<'_>, code: &str) -> bool {
    scope.as_ref().is_none_or(|set| {
        set.systems.iter().enumerate().any(|(i, s)| {
            s.system == system.system
                && s.version == system.version
                && set.members.contains(&(i, code))
        })
    })
}
