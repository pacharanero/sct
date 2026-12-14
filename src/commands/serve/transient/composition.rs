// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 ValueSet.compose over a bounded request-local resource index.
use super::*;

struct Resolver<'a, 'p> {
    regex_budget: usize,
    missing: Option<unresolved::Missing>,
    definitions: Vec<&'a Value>,
    annotations: HashMap<Member<'a>, &'a Value>,
    applied: Vec<(&'static str, String)>,
    validating: bool,
    resources: Vec<&'a Value>,
    systems: Vec<System<'a>>,
    pins: HashMap<&'p str, Pins<'p>>,
    defaults: HashMap<&'p str, &'p str>,
    registry: &'p ValueSetRegistry,
    stack: Vec<&'a Value>,
    remaining: usize,
}

#[derive(Default)]
struct Pins<'p> {
    default: Option<&'p str>,
    force: Option<&'p str>,
    check: Option<&'p str>,
}

fn optional<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>, FhirError> {
    value.get(key).map(|_| string(value, key)).transpose()
}

fn list(v: &Value) -> Result<&[Value], FhirError> {
    v.as_array()
        .filter(|a| !a.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(invalid)
}

// Only the stable numeric subset is ordered. Never compare versions as text.
pub(super) fn numeric_version(v: &str) -> Option<[u64; 3]> {
    let mut fields = v.split('.');
    let mut parts = [0; 3];
    for part in &mut parts {
        let s = fields.next()?;
        if (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *part = s.parse().ok()?;
    }
    fields.next().is_none().then_some(parts)
}

// A compose extension may constrain expansion. Accept only parameters for
// which we can honour the exact meaning, including in imported definitions.
#[derive(Default)]
struct ExpansionOptions<'a> {
    language: Option<&'a str>,
    versions_match: Option<bool>,
}

fn expansion_options(compose: &Value) -> Result<ExpansionOptions<'_>, FhirError> {
    let mut options = ExpansionOptions::default();
    let Some(extensions) = compose.get("extension") else {
        return Ok(options);
    };
    for extension in list(extensions)? {
        if !only(extension, &["url", "extension"])
            || extension["url"]
                != "http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter"
        {
            return Err(invalid());
        }
        let [a, b] = list(&extension["extension"])? else {
            return Err(invalid());
        };
        let (name, value) = if a["url"] == "name" { (a, b) } else { (b, a) };
        if !only(name, &["url", "valueCode"]) || name["url"] != "name" || value["url"] != "value" {
            return Err(invalid());
        }
        match string(name, "valueCode")? {
            "displayLanguage"
                if options.language.is_none() && only(value, &["url", "valueCode"]) =>
            {
                let tag = string(value, "valueCode")?;
                validate_languages(tag)?;
                options.language = Some(tag);
            }
            "versionsMatch"
                if options.versions_match.is_none() && only(value, &["url", "valueString"]) =>
            {
                options.versions_match = Some(
                    string(value, "valueString")?
                        .parse()
                        .map_err(|_| invalid())?,
                );
            }
            _ => return Err(invalid()),
        }
    }
    Ok(options)
}

fn validate_languages(list: &str) -> Result<(), FhirError> {
    for (i, tag) in list.split(',').map(str::trim).enumerate() {
        if i >= 16 || (tag != "*" && language_tag(tag).is_err()) {
            let mut error = FhirError::invalid(format!("Invalid displayLanguage: '{list}'"));
            error.code = "processing";
            error.terminology = Some(("invalid-display", "INVALID_DISPLAY_NAME"));
            return Err(error);
        }
    }
    Ok(())
}

// HTTP quality factors order preferences; they are not part of a FHIR
// language code. Preserve wire order for equal weights.
fn preferred_languages(header: &str) -> Option<String> {
    let mut tags = Vec::new();
    for (i, part) in header.split(',').enumerate() {
        if i >= 16 {
            return None;
        }
        let (tag, q) = if let Some((tag, param)) = part.split_once(';') {
            let q = param.trim().strip_prefix("q=")?;
            let (whole, fraction) = q.split_once('.').unwrap_or((q, ""));
            if !matches!(whole, "0" | "1")
                || fraction.len() > 3
                || !fraction.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let weight = whole.parse::<u16>().ok()? * 1000
                + format!("{fraction:0<3}").parse::<u16>().ok()?;
            if weight > 1000 {
                return None;
            }
            (tag, weight)
        } else {
            (part, 1000)
        };
        if q > 0 {
            tags.push((q, tag.trim()));
        }
    }
    tags.sort_by_key(|(q, _)| std::cmp::Reverse(*q));
    let tags = tags
        .into_iter()
        .map(|(_, tag)| tag)
        .collect::<Vec<_>>()
        .join(", ");
    (!tags.is_empty() && tags != "*").then_some(tags)
}

// The whole-system difference of two explicit releases compares codes by
// default. This does not merge versioned includes or enumerated exclusions.
fn versions_match(compose: &Value) -> Result<bool, FhirError> {
    if let Some(value) = expansion_options(compose)?.versions_match {
        return Ok(value);
    }
    let (Some([include]), Some([exclude])) = (
        compose["include"].as_array().map(Vec::as_slice),
        compose["exclude"].as_array().map(Vec::as_slice),
    ) else {
        return Ok(false);
    };
    Ok([include, exclude]
        .iter()
        .all(|g| only(g, &["system", "version"]) && g["version"].is_string())
        && include["system"] == exclude["system"]
        && include["version"] != exclude["version"])
}

fn declared_semver(r: &Value) -> bool {
    let coding = r.get("versionAlgorithmCoding").or_else(||r["extension"].as_array()?.iter().find(|e|e["url"]=="http://hl7.org/fhir/5.0/StructureDefinition/extension-CanonicalResource.versionAlgorithm")?.get("valueCoding"));
    coding.is_some_and(|c| {
        c["system"] == "http://hl7.org/fhir/version-algorithm" && c["code"] == "semver"
    })
}

fn version_matches(actual: Option<&str>, expected: &str) -> bool {
    if let Some(major) = expected.strip_suffix(".x.x") {
        return actual
            .and_then(numeric_version)
            .is_some_and(|v| v[0].to_string() == major);
    }
    if let Some(prefix) = expected.strip_suffix(".x") {
        let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !prefix
            .split_once('.')
            .is_some_and(|(major, minor)| numeric(major) && numeric(minor))
        {
            return false;
        }
        return actual.is_some_and(|v| {
            v.strip_prefix(prefix)
                .and_then(|s| s.strip_prefix('.'))
                .is_some_and(numeric)
        });
    }
    actual == Some(expected)
}

pub(super) fn check_resources(resources: &[&Value]) -> Result<(), FhirError> {
    if resources.len() > 64 {
        return Err(invalid());
    }
    let mut identities = HashSet::new();
    for &r in resources {
        let kind = string(r, "resourceType")?;
        let uri = string(r, "url")?;
        let version = optional(r, "version")?;
        if !matches!(kind, "CodeSystem" | "ValueSet")
            || !valid_fhir_uri(uri)
            || uri.contains(['|', '#'])
            || version.is_some_and(|v| v.contains(['|', '#']) || v.contains(char::is_whitespace))
            || !identities.insert((kind, uri, version))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

impl<'a> Set<'a> {
    pub(in crate::commands::serve) fn new(
        params: &[(String, String)],
        resources: &[&'a Value],
        registry: &ValueSetRegistry,
        operation: OperationKind,
        headers: &HeaderMap,
        inline: Option<&'a Value>,
    ) -> Result<Self, FhirError> {
        check_resources(resources)?;
        let mut pins: HashMap<&str, Pins> = HashMap::new();
        let mut defaults = HashMap::new();
        for (key, value) in params {
            if key == "default-valueset-version" {
                let (uri, version) = value.split_once('|').ok_or_else(invalid)?;
                if version.is_empty()
                    || defaults.insert(uri, version).is_some()
                    || !resources
                        .iter()
                        .any(|r| r["resourceType"] == "ValueSet" && r["url"] == uri)
                {
                    return Err(invalid());
                }
                continue;
            }
            if !matches!(
                key.as_str(),
                "system-version" | "force-system-version" | "check-system-version"
            ) {
                continue;
            }
            let (uri, version) = value.split_once('|').ok_or_else(invalid)?;
            let controls = pins.entry(uri).or_default();
            let slot = match key.as_str() {
                "system-version" => &mut controls.default,
                "force-system-version" => &mut controls.force,
                _ => &mut controls.check,
            };
            if version.is_empty() || slot.replace(version).is_some() {
                return Err(invalid());
            }
        }
        let mut resolver = Resolver {
            regex_budget: 16,
            missing: None,
            definitions: vec![],
            annotations: HashMap::new(),
            applied: vec![],
            validating: matches!(operation, OperationKind::ValueSetValidateCode),
            resources: resources.to_vec(),
            systems: vec![],
            pins,
            defaults,
            registry,
            stack: vec![],
            remaining: 256,
        };
        let definition = if let Some(vs) = inline {
            if param(params, "url").is_some()
                || param(params, "valueSetVersion").is_some()
                || resources.len() >= 64
            {
                return Err(invalid());
            }
            if let Some(url) = optional(vs, "url")? {
                if resources
                    .iter()
                    .any(|r| r["resourceType"] == "ValueSet" && r["url"] == url)
                {
                    return Err(FhirError::invalid("ambiguous inline ValueSet identity"));
                }
            }
            vs
        } else {
            resolver.resolve(
                "ValueSet",
                param(params, "url").ok_or_else(invalid)?,
                param(params, "valueSetVersion"),
            )?
        };
        let default_language = optional(definition, "language")?
            .map(language_tag)
            .transpose()?;
        let header_language = headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|h| h.to_str().ok())
            .and_then(preferred_languages);
        let display_language = param(params, "displayLanguage")
            .or(expansion_options(&definition["compose"])?.language)
            .or(header_language.as_deref())
            .or(default_language);
        let display_language = display_language
            .map(|list| {
                // The terminal zero-quality wildcard forbids falling back to
                // another language. Do not silently ignore other quality weights.
                if !resolver.validating {
                    if let Some((preferred, fallback)) = list.rsplit_once(',') {
                        if matches!(fallback.trim(), "*; q=0" | "*;q=0") && !preferred.contains('*')
                        {
                            validate_languages(preferred)?;
                            return Ok(format!("{}, *; q=0", preferred.trim()));
                        }
                    }
                }
                validate_languages(list)?;
                Ok::<_, FhirError>(list.to_owned())
            })
            .transpose()?;
        let mut order = match resolver.compose(definition) {
            Ok(order) => order,
            Err(_) if resolver.validating && resolver.missing.is_some() => {
                // No membership or expansion from a partially evaluated graph.
                resolver.systems.clear();
                Vec::new()
            }
            Err(e) => return Err(e),
        };
        // A whole-system wildcard permits validation of an explicitly coded
        // older release. Never bypass a list, filter, exclusion or forced pin.
        let compose = &definition["compose"];
        if resolver.missing.is_none() && resolver.validating && only(compose, &["include"]) {
            if let [group] = list(&compose["include"])? {
                if only(group, &["system", "version"])
                    && group["version"].as_str().is_some_and(|v| v.ends_with(".x"))
                {
                    let uri = string(group, "system")?;
                    let wildcard = string(group, "version")?;
                    let pins = resolver.pins.get(uri);
                    if pins.and_then(|p| p.force).is_none() {
                        for &cs in resources {
                            let version = cs["version"].as_str();
                            if cs["resourceType"] != "CodeSystem"
                                || cs["url"] != uri
                                || !version_matches(version, wildcard)
                                || !declared_semver(cs)
                                || cs["status"] != "active"
                                || version == resolver.systems[0].version
                            {
                                continue;
                            }
                            if cs.get("modifierExtension").is_some()
                                || cs.get("implicitRules").is_some()
                            {
                                return Err(invalid());
                            }
                            let mut source = System::new(cs)?;
                            source.failed_check = pins
                                .and_then(|p| p.check)
                                .filter(|v| !version_matches(version, v))
                                .map(str::to_owned);
                            source.explicit_only = true;
                            let index = resolver.systems.len();
                            order.extend(source.order.iter().map(|&code| (index, code)));
                            resolver.systems.push(source);
                        }
                    }
                }
            }
        }
        if resolver.missing.is_none()
            && resolver
                .pins
                .keys()
                .any(|uri| !resolver.systems.iter().any(|s| s.system == *uri))
        {
            return Err(invalid());
        }
        if resolver.missing.is_none() {
            supplement::apply(
                &mut resolver.systems,
                &resolver.definitions,
                resources,
                params,
            )?;
        }
        if !resolver.validating {
            order_versions(&resolver.systems, &mut order);
        }
        Ok(Self {
            missing: resolver.missing,
            definitions: resolver.definitions,
            annotations: resolver.annotations,
            versions_match: versions_match(compose)?,
            applied: resolver.applied,
            resources: resources.to_vec(),
            alternatives: (0..resources.len())
                .map(|_| std::cell::OnceCell::new())
                .collect(),
            definition,
            display_language,
            url: if definition.get("url").is_some() {
                canonical(definition)?
            } else {
                "(unidentified)".into()
            },
            systems: resolver.systems,
            members: order.iter().copied().collect(),
            order,
        })
    }
}

/// Sort only the slots occupied by the same system/code. Keep unrelated codes
/// in the order established by composition, including across page boundaries.
fn order_versions<'a>(systems: &[System<'a>], order: &mut [Member<'a>]) {
    let mut repeated = HashSet::new();
    let mut seen = HashSet::new();
    for s in systems {
        if !seen.insert(s.system) {
            repeated.insert(s.system);
        }
    }
    if repeated.is_empty() {
        return;
    }
    let mut positions = HashMap::new();
    for (pos, &(idx, code)) in order.iter().enumerate() {
        if repeated.contains(systems[idx].system) {
            positions
                .entry(systems[idx].merge_key(code))
                .or_insert_with(Vec::new)
                .push(pos);
        }
    }
    for slots in positions.values().filter(|p| p.len() > 1) {
        let mut versions: Vec<_> = slots.iter().map(|&i| order[i]).collect();
        // Mixed explicit and default includes retain their declared order.
        if versions
            .iter()
            .any(|&(i, _)| systems[i].version_origin.is_some())
        {
            continue;
        }
        if versions
            .iter()
            .all(|&(i, _)| systems[i].version.and_then(numeric_version).is_some())
        {
            versions.sort_by_cached_key(|&(i, _)| {
                std::cmp::Reverse(systems[i].version.and_then(numeric_version))
            });
            for (&pos, member) in slots.iter().zip(versions) {
                order[pos] = member;
            }
        }
    }
}

impl<'a> Resolver<'a, '_> {
    fn charge(&mut self) -> Result<(), FhirError> {
        self.remaining = self.remaining.checked_sub(1).ok_or_else(|| {
            FhirError::invalid("ValueSet composition exceeds the evaluation limit")
        })?;
        Ok(())
    }

    fn resolve(
        &self,
        kind: &str,
        canonical: &str,
        pin: Option<&str>,
    ) -> Result<&'a Value, FhirError> {
        let (uri, embedded) = canonical
            .split_once('|')
            .map_or((canonical, None), |(u, v)| (u, Some(v)));
        if embedded.is_some() && pin.is_some() && embedded != pin {
            return Err(invalid());
        }
        let requested = embedded.or(pin).or_else(|| {
            if kind == "ValueSet" {
                self.defaults.get(uri).copied()
            } else {
                None
            }
        });
        // Bundled R4 dependencies are only used in the absence of a supplied
        // identity. A mismatched request pin must never fall back to core.
        if !self
            .resources
            .iter()
            .any(|r| r["resourceType"] == kind && r["url"] == uri)
        {
            if let Some(resource) = super::core_r4::dependency(kind, uri, requested) {
                return Ok(resource);
            }
        }
        resolve_resource(&self.resources, kind, uri, requested)
    }
}

pub(super) fn resolve_resource<'a>(
    resources: &[&'a Value],
    kind: &str,
    uri: &str,
    requested: Option<&str>,
) -> Result<&'a Value, FhirError> {
    let mut selected: Option<&Value> = None;
    for &r in resources {
        if r["resourceType"] != kind || r["url"] != uri {
            continue;
        }
        if requested.is_some_and(|v| !version_matches(r["version"].as_str(), v)) {
            continue;
        }
        if let Some(previous) = selected {
            let ambiguous = || FhirError::invalid("ambiguous tx-resource version");
            let numeric_default = matches!(kind, "ValueSet" | "CodeSystem")
                && requested.is_none()
                && [previous, r].iter().all(|v| {
                    v.get("versionAlgorithmCoding").is_none()
                        && v.get("versionAlgorithmString").is_none()
                        && v.get("extension").is_none()
                        && (kind == "ValueSet"
                            || (v["publisher"].as_str().is_some_and(|s| !s.is_empty())
                                && v["publisher"] == r["publisher"]
                                && v["status"] == "active"
                                && v["content"] == "complete"
                                && v["caseSensitive"] == r["caseSensitive"]))
                });
            if !(numeric_default || declared_semver(previous) && declared_semver(r)) {
                return Err(ambiguous());
            }
            let number = |v: &Value| {
                v["version"]
                    .as_str()
                    .and_then(numeric_version)
                    .ok_or_else(ambiguous)
            };
            if number(previous)? > number(r)? {
                continue;
            }
        }
        selected = Some(r);
    }
    let r = selected.ok_or_else(|| {
        if kind == "ValueSet" {
            let id = requested.map_or_else(|| uri.to_owned(), |v| format!("{uri}|{v}"));
            let mut err = FhirError::not_found(format!(
                "A definition for the value Set '{id}' could not be found"
            ));
            err.terminology = Some(("not-found", "Unable_to_resolve_value_Set_"));
            err
        } else if let Some(version) = requested {
            let mut err = FhirError::invalid(unknown_version(
                resources,
                uri,
                version,
                "the value set cannot be expanded",
            ));
            err.code = "not-found";
            err.terminology = Some(("not-found", "UNKNOWN_CODESYSTEM_VERSION_EXP"));
            err
        } else {
            invalid()
        }
    })?;
    if !usable_status(r) || r.get("modifierExtension").is_some() || r.get("implicitRules").is_some()
    {
        return Err(invalid());
    }
    Ok(r)
}

fn usable_status(r: &Value) -> bool {
    matches!(r["status"].as_str(), Some("active" | "draft"))
        || (r.get("status").is_none() && r.get("version").is_none())
}

impl<'a> Resolver<'a, '_> {
    fn system(&mut self, group: &'a Value, exclusion: bool) -> Result<usize, FhirError> {
        let uri = string(group, "system")?;
        if uri.contains('|') {
            return Err(invalid());
        }
        let controls = self.pins.get(uri);
        let declared = optional(group, "version")?;
        let forced = controls.and_then(|p| p.force);
        let pin = forced.or(declared);
        // Unversioned exclusions share the system already selected for the
        // corresponding include, but never guess between several versions.
        if exclusion && pin.is_none() {
            let mut found = self
                .systems
                .iter()
                .enumerate()
                .filter(|(_, s)| s.system == uri);
            if let Some((i, _)) = found.next() {
                if found.next().is_some() {
                    return Err(FhirError::invalid("ambiguous exclusion version"));
                }
                return Ok(i);
            }
        }
        // A check may select a version for an otherwise unconstrained include,
        // but must never override an explicit include or a request default.
        let default = controls.and_then(|p| p.default);
        let check = controls.and_then(|p| p.check);
        let mut requested = pin.or(default);
        if requested.is_none()
            && check.is_some_and(|v| {
                self.resources.iter().any(|r| {
                    r["resourceType"] == "CodeSystem"
                        && r["url"] == uri
                        && version_matches(r["version"].as_str(), v)
                })
            })
        {
            requested = check;
        }
        let cs = self
            .resolve("CodeSystem", uri, requested)
            .inspect_err(|err| {
                if err.code == "not-found"
                    || !self
                        .resources
                        .iter()
                        .any(|r| r["resourceType"] == "CodeSystem" && r["url"] == uri)
                {
                    self.missing = Some(unresolved::Missing::System {
                        uri: uri.to_owned(),
                        version: requested.map(str::to_owned),
                        default: default.or(check).map(str::to_owned),
                    });
                }
            })?;
        let applied = if let Some(v) = forced {
            Some(("force-system-version", v))
        } else if declared.is_none() {
            default
                .map(|v| ("system-version", v))
                .or_else(|| check.map(|v| ("check-system-version", v)))
        } else {
            None
        };
        if let Some((name, v)) = applied {
            let control = (name, format!("{uri}|{v}"));
            if !self.applied.contains(&control) {
                self.applied.push(control);
            }
        }
        let failed_check = controls
            .and_then(|p| p.check)
            .filter(|v| !version_matches(cs["version"].as_str(), v));
        if let Some(required) = failed_check {
            if !self.validating {
                let mut err =
                    FhirError::invalid(version_check(uri, string(cs, "version")?, required));
                err.code = "exception";
                err.terminology = Some(("version-error", "VALUESET_VERSION_CHECK"));
                return Err(err);
            }
        }
        if let Some(i) = self.systems.iter().position(|s| std::ptr::eq(cs, s.source)) {
            return Ok(i);
        }
        if self.systems.iter().any(|s| {
            s.system == uri
                && (s.version.is_none()
                    || cs.get("version").is_none()
                    || s.source["caseSensitive"] != cs["caseSensitive"])
        }) {
            return Err(invalid());
        }
        // A fragment can enumerate its own known members, but never prove a
        // negative or serve as the exclusion side of a larger composition.
        let simple_fragment =
            self.stack.len() == 1 && !exclusion && only(group, &["system", "version"]) && {
                let compose = &self.stack[0]["compose"];
                only(compose, &["include"]) && list(&compose["include"])?.len() == 1
            };
        let mut system = System::index(cs, simple_fragment)?;
        system.version_origin = match (forced, declared, default) {
            (Some(v), _, _) => Some((declared.unwrap_or_default().to_owned(), v.to_owned())),
            (_, None, Some(v)) => Some((String::new(), v.to_owned())),
            (_, None, None) => Some((String::new(), requested.unwrap_or_default().to_owned())),
            _ => None,
        };
        system.failed_check = failed_check.map(str::to_owned);
        self.systems.push(system);
        Ok(self.systems.len() - 1)
    }

    fn compose(&mut self, vs: &'a Value) -> Result<Vec<Member<'a>>, FhirError> {
        self.charge()?;
        if self.stack.iter().any(|r| std::ptr::eq(*r, vs)) {
            let mut error =
                FhirError::invalid(format!("cyclic ValueSet import: {}", canonical(vs)?));
            error.code = "processing";
            error.terminology = Some(("vs-invalid", "VALUESET_CIRCULAR_REFERENCE"));
            return Err(error);
        }
        if self.stack.len() >= 16 {
            return Err(FhirError::invalid("overly deep ValueSet import"));
        }
        let url = optional(vs, "url")?;
        let compose = &vs["compose"];
        if vs["resourceType"] != "ValueSet"
            || !usable_status(vs)
            || (vs.get("status").is_none() && !self.resources.iter().any(|r| std::ptr::eq(*r, vs)))
            || vs.get("implicitRules").is_some()
            || vs.get("modifierExtension").is_some()
            || url.is_some_and(|u| {
                !valid_fhir_uri(u)
                    || u.contains(['|', '#'])
                    || self.registry.resolve_url(u).is_some()
                    || parse_implicit(u).is_some()
            })
            || optional(vs, "version")?
                .is_some_and(|v| v.contains(['|', '#']) || v.contains(char::is_whitespace))
            || vs.get("expansion").is_some()
            || !only(compose, &["include", "exclude", "inactive", "extension"])
        {
            return Err(invalid());
        }
        if let Some(contained) = vs.get("contained") {
            let children = list(contained)?;
            if children.len() + self.resources.len() + 1 > 64 {
                return Err(invalid());
            }
            let mut ids = HashSet::new();
            for child in children {
                let id = string(child, "id")?;
                if id.len() > 64
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
                    || !ids.insert(id)
                    || child["resourceType"] != "ValueSet"
                    || child.get("contained").is_some()
                {
                    return Err(invalid());
                }
            }
        }
        let merge = versions_match(compose)?;
        if !self.definitions.iter().any(|r| std::ptr::eq(*r, vs)) {
            self.definitions.push(vs);
        }
        self.stack.push(vs);
        let mut order = vec![];
        let mut members = HashSet::new();
        for (idx, group) in list(&compose["include"])?.iter().enumerate() {
            for member in self.group(group, false, idx)? {
                if members.insert(member) {
                    order.push(member);
                }
            }
        }
        let mut excluded = HashSet::new();
        if let Some(groups) = compose.get("exclude") {
            for (idx, group) in list(groups)?.iter().enumerate() {
                for member in self.group(group, true, idx)? {
                    members.remove(&member);
                    if merge {
                        excluded.insert(self.systems[member.0].merge_key(member.1));
                    }
                }
            }
        }
        let allow_inactive = compose
            .get("inactive")
            .map(|v| v.as_bool().ok_or_else(invalid))
            .transpose()?
            .unwrap_or(true);
        order.retain(|&(i, code)| {
            members.contains(&(i, code))
                && (excluded.is_empty() || !excluded.contains(&self.systems[i].merge_key(code)))
                && (allow_inactive || !inactive(self.systems[i].concepts[code]))
        });
        // Keep the first position of each system/code. For explicitly merged
        // versions choose the highest stable numeric release, never input order.
        if merge {
            let mut positions = HashMap::new();
            let mut merged: Vec<Member> = Vec::new();
            for (idx, code) in order {
                let source = &self.systems[idx];
                let pos = *positions
                    .entry(source.merge_key(code))
                    .or_insert(merged.len());
                if pos == merged.len() {
                    merged.push((idx, code));
                    continue;
                }
                let rank = |i: usize| {
                    self.systems[i]
                        .version
                        .and_then(numeric_version)
                        .ok_or_else(|| {
                            FhirError::invalid("cannot order merged CodeSystem versions")
                        })
                };
                if rank(idx)? > rank(merged[pos].0)? {
                    merged[pos] = (idx, code);
                }
            }
            order = merged;
        }
        self.stack.pop();
        Ok(order)
    }

    fn group(
        &mut self,
        group: &'a Value,
        exclusion: bool,
        index: usize,
    ) -> Result<Vec<Member<'a>>, FhirError> {
        self.charge()?;
        if !only(
            group,
            &[
                "system",
                "version",
                "concept",
                "filter",
                "valueSet",
                "extension",
            ],
        ) || group.get("concept").is_some() && group.get("filter").is_some()
        {
            return Err(invalid());
        }
        let mut result: Option<Vec<Member>> = None;
        if let Some(ext) = group.get("extension") {
            for e in list(ext)? {
                // Only opaque, non-modifying string annotations. Never echo
                // arbitrary extensions in the expanded definition.
                if !only(e, &["url", "valueString"])
                    || !valid_fhir_uri(string(e, "url")?)
                    || string(e, "url")?.starts_with("http://hl7.org/fhir/StructureDefinition/")
                {
                    return Err(invalid());
                }
                string(e, "valueString")?;
            }
        }
        if group.get("system").is_some() {
            let i = self.system(group, exclusion)?;
            let source = &self.systems[i];
            let mut codes = if let Some(entries) = group.get("concept") {
                let mut unique = HashSet::new();
                list(entries)?
                    .iter()
                    .map(|item| {
                        let submitted = string(item, "code")?;
                        if !valid_fhir_code(submitted) {
                            return Err(invalid());
                        }
                        let Some(code) = source.canonical_code(submitted) else {
                            // A complete CodeSystem can disprove an enumerated
                            // code. Never add it or infer absence from fragments.
                            if !only(item, &["code"]) || source.source["content"] != "complete" {
                                return Err(invalid());
                            }
                            return Ok(None);
                        };
                        if !only(item, &["code", "extension", "designation"])
                            || !unique.insert(code)
                        {
                            return Err(invalid());
                        }
                        if item.get("extension").is_some() || item.get("designation").is_some() {
                            properties::check_annotation(item)?;
                            if !exclusion {
                                self.annotations.insert((i, code), item);
                            }
                        }
                        Ok(Some(code))
                    })
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .flatten()
                    .collect()
            } else {
                source.order.clone()
            };
            if let Some(filters) = group.get("filter") {
                for (position, filter) in list(filters)?.iter().enumerate() {
                    self.charge()?;
                    if filter.get("value").is_none() {
                        let kind = if exclusion { "exclude" } else { "include" };
                        let property = string(filter, "property")?;
                        let op = string(filter, "op")?;
                        let system = self.systems[i].system;
                        let mut error=FhirError::invalid(format!("The system {system} filter with property = {property}, op = {op} has no value")).at(format!("ValueSet.compose.{kind}[{index}].filter[{position}]"));
                        error.terminology =
                            Some(("vs-invalid", "UNABLE_TO_HANDLE_SYSTEM_FILTER_WITH_NO_VALUE"));
                        return Err(error);
                    }
                    if filter["op"] == "regex" {
                        self.regex_budget = self.regex_budget.checked_sub(1).ok_or_else(|| {
                            FhirError::too_costly("too many regular expression filters")
                        })?;
                    }
                    let eligible = self.systems[i].filter_codes(filter)?;
                    codes.retain(|code| eligible.contains(code));
                }
            }
            result = Some(codes.into_iter().map(|code| (i, code)).collect());
        } else if !only(group, &["valueSet"]) {
            return Err(invalid());
        }
        // Within one include, each imported ValueSet is an additional constraint.
        if let Some(imports) = group.get("valueSet") {
            for import in list(imports)? {
                let url = import.as_str().ok_or_else(invalid)?;
                if let Some(version) = self.defaults.get(url) {
                    let entry = ("default-valueset-version", format!("{url}|{version}"));
                    if !self.applied.contains(&entry) {
                        self.applied.push(entry);
                    }
                }
                // A fragment is private to the containing resource. It must
                // never resolve against a sibling's id or the canonical index.
                let vs = if let Some(id) = url.strip_prefix('#') {
                    let owner = self.stack.last().ok_or_else(invalid)?;
                    list(&owner["contained"])?
                        .iter()
                        .find(|v| v["id"] == id)
                        .ok_or_else(invalid)?
                } else {
                    self.resolve("ValueSet", url, None).map_err(|mut err| {
                        if err.code == "not-found" {
                            self.missing =
                                Some(unresolved::Missing::Import(err.diagnostics.clone()));
                            if self.defaults.contains_key(url) {
                                err.terminology = Some(("not-found", "VS_EXP_IMPORT_UNK_PINNED"));
                            }
                        }
                        err
                    })?
                };
                let imported = self.compose(vs)?;
                if let Some(current) = &mut result {
                    let allowed: HashSet<_> = imported.into_iter().collect();
                    current.retain(|m| allowed.contains(m));
                } else {
                    result = Some(imported);
                }
            }
        }
        result.ok_or_else(invalid)
    }
}

impl<'a> System<'a> {
    fn merge_key(&self, code: &'a str) -> (&'a str, std::borrow::Cow<'a, str>) {
        let key = if self.folded.is_some() {
            std::borrow::Cow::Owned(code.to_ascii_lowercase())
        } else {
            std::borrow::Cow::Borrowed(code)
        };
        (self.system, key)
    }

    fn filter_codes(&self, filter: &Value) -> Result<HashSet<&'a str>, FhirError> {
        let property = string(filter, "property")?;
        if only(filter, &["property", "op", "value"])
            && matches!(filter["op"].as_str(), Some("regex" | "="))
            && !self.boolean_properties.contains(property)
        {
            return self.text_filter(property, string(filter, "value")?, filter["op"] == "regex");
        }
        if self.boolean_properties.contains(property) {
            if !only(filter, &["property", "op", "value"]) {
                return Err(invalid());
            }
            let op = string(filter, "op")?;
            let value = string(filter, "value")?;
            if !matches!(op, "=" | "in" | "not-in")
                || (op == "=" && value.contains(','))
                || value
                    .split(',')
                    .any(|v| !matches!(v.to_ascii_lowercase().as_str(), "true" | "false"))
            {
                return Err(invalid());
            }
            let yes = value.split(',').any(|v| v == "true");
            let no = value.split(',').any(|v| v == "false");
            return Ok(self
                .order
                .iter()
                .copied()
                .filter(|code| {
                    let present = boolean_property(self.concepts[code], property)
                        .is_some_and(|v| if v { yes } else { no });
                    present != (op == "not-in")
                })
                .collect());
        }
        if !only(filter, &["property", "op", "_op", "value"])
            || !matches!(string(filter, "property")?, "concept" | "code")
            || self.property_hierarchy
            || self
                .source
                .get("hierarchyMeaning")
                .is_some_and(|v| v != "is-a")
        {
            return Err(invalid());
        }
        let root = self
            .canonical_code(string(filter, "value")?)
            .ok_or_else(invalid)?;
        let concept = self.concepts.get(root).ok_or_else(invalid)?;
        // The R4 wire format carries the later child-of operator on the primitive.
        let op = if let Some(encoded) = filter.get("_op") {
            let [extension] = list(&encoded["extension"])? else {
                return Err(invalid());
            };
            if filter.get("op").is_some() || !only(encoded,&["extension"])
                || !only(extension,&["url","valueCode"])
                || extension["url"] != "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.compose.include.filter.op"
                || extension["valueCode"] != "child-of" { return Err(invalid()); }
            "child-of"
        } else {
            string(filter, "op")?
        };
        if !matches!(op, "is-a" | "descendent-of" | "is-not-a" | "child-of") {
            return Err(FhirError::invalid("unsupported hierarchy operator"));
        }
        let mut members = HashSet::new();
        if matches!(op, "is-a" | "is-not-a") {
            members.insert(string(concept, "code")?);
        }
        let mut pending = vec![*concept];
        while let Some(parent) = pending.pop() {
            if let Some(children) = parent.get("concept") {
                for child in list(children)? {
                    members.insert(string(child, "code")?);
                    if op != "child-of" {
                        pending.push(child);
                    }
                }
            }
        }
        if op == "is-not-a" {
            return Ok(self
                .order
                .iter()
                .copied()
                .filter(|code| !members.contains(code))
                .collect());
        }
        Ok(members)
    }

    fn text_filter(
        &self,
        property: &str,
        value: &str,
        pattern: bool,
    ) -> Result<HashSet<&'a str>, FhirError> {
        let key = match property {
            "code" => None,
            _ => {
                let declared = self.source["property"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["code"] == property)
                    .ok_or_else(invalid)?;
                Some(match string(declared, "type")? {
                    "string" => "valueString",
                    "code" => "valueCode",
                    _ => return Err(invalid()),
                })
            }
        };
        let regex = if pattern {
            if value.len() > 512 {
                return Err(FhirError::too_costly(
                    "regular expression exceeds 512 bytes",
                ));
            }
            // Compile once per filter. Grouping keeps alternation inside both
            // absolute anchors. Bound the compiled program as well as the DFA.
            Some(
                regex::RegexBuilder::new(&format!(r"\A(?:{value})\z"))
                    .size_limit(256 * 1024)
                    .dfa_size_limit(512 * 1024)
                    .nest_limit(32)
                    .build()
                    .map_err(|_| FhirError::invalid("invalid or oversized regular expression"))?,
            )
        } else {
            None
        };
        let matches = |s: &str| {
            regex
                .as_ref()
                .map_or_else(|| s == value, |re| re.is_match(s))
        };
        let exact_code = if !pattern && key.is_none() {
            self.canonical_code(value)
        } else {
            None
        };
        let mut result = HashSet::new();
        for &code in &self.order {
            if let Some(field) = key {
                for p in self.concepts[code]["property"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| p["code"] == property)
                {
                    if !only(p, &["code", field]) {
                        return Err(invalid());
                    }
                    if matches(string(p, field)?) {
                        result.insert(code);
                    }
                }
            } else if exact_code == Some(code) || (pattern && matches(code)) {
                result.insert(code);
            }
        }
        Ok(result)
    }
}
