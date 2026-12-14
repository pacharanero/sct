// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Page limits and release metadata for installed SNOMED expansions.
use super::{
    fhir::SNOMED_SYSTEM, flag, pagination_usize, param, snomed_pin_version, FhirError,
    DEFAULT_EXPANSION_COUNT, MAX_EXPANSION_COUNT,
};
use serde_json::{json, Value};

pub(super) const MAX_PLAIN_PAGE: usize = 5000;

#[derive(clap::Args, Debug, Clone, Copy)]
pub struct ExpansionOptions {
    /// Include loaded inactive concepts in installed SNOMED expansions unless
    /// the client specifies activeOnly=true. For historical data review.
    #[arg(long)]
    pub include_inactive_by_default: bool,

    /// Default page size for plain SNOMED system and ECL expansions (1-1000).
    #[arg(long, default_value_t = DEFAULT_EXPANSION_COUNT as u16, value_parser = clap::value_parser!(u16).range(1..=1000))]
    pub snomed_page_size: u16,

    /// Maximum page size for plain SNOMED system and ECL expansions (1000-5000).
    #[arg(long, default_value_t = MAX_EXPANSION_COUNT as u16, value_parser = clap::value_parser!(u16).range(1000..=5000))]
    pub max_snomed_page_size: u16,
}

impl Default for ExpansionOptions {
    fn default() -> Self {
        Self {
            include_inactive_by_default: false,
            snomed_page_size: DEFAULT_EXPANSION_COUNT as u16,
            max_snomed_page_size: MAX_EXPANSION_COUNT as u16,
        }
    }
}

impl ExpansionOptions {
    /// Properties such as ancestor can multiply the size of every entry.
    /// Retain the standard limit for enriched responses.
    pub(super) fn page_size(
        &self,
        params: &[(String, String)],
        standard: usize,
    ) -> Result<usize, FhirError> {
        if flag(params, "includeDesignations")
            || param(params, "designation").is_some()
            || param(params, "property").is_some()
        {
            return Ok(standard);
        }
        let limit = usize::from(self.max_snomed_page_size).min(MAX_PLAIN_PAGE);
        let default = if flag(params, "allowMaximumSizeExpansion") {
            limit
        } else {
            usize::from(self.snomed_page_size)
        };
        Ok(pagination_usize(params, "count", default)?.min(limit))
    }
}

/// An enumerated set can be closed. A SNOMED expression can describe more
/// than the pre-coordinated concept IDs available to this server.
#[derive(Clone, Copy)]
pub(super) enum Scope {
    Enumerated,
    Constraint,
    Whole,
}

impl Scope {
    pub(super) fn ecl(expression: Option<&str>) -> Self {
        if expression.is_some() {
            Self::Constraint
        } else {
            Self::Whole
        }
    }
}

/// Describe an expansion only after the caller has verified every release pin.
pub(super) fn describe(
    out: &mut Value,
    conn: &rusqlite::Connection,
    release: Option<&str>,
    params: &[(String, String)],
    definition: Option<&Value>,
    scope: Scope,
    active_only: bool,
) -> Result<(), FhirError> {
    let pins = params.iter().filter(|(k, v)| {
        matches!(k.as_str(), "system-version" | "check-system-version")
            && snomed_pin_version(v).is_some()
    });
    if definition.is_none() && pins.clone().next().is_none() {
        return Ok(());
    }
    let release = release.ok_or_else(|| FhirError::invalid("missing release metadata"))?;
    let expansion = &mut out["expansion"];
    let returned = expansion["contains"].as_array().map_or(0, Vec::len);
    let complete_page = expansion["offset"] == 0 && expansion["total"] == returned;
    let controls = expansion["parameter"]
        .as_array_mut()
        .expect("expansion parameters");
    // A server default is not a client-supplied count. Keep reporting the
    // effective page size when the server limited or paged the result.
    if complete_page && param(params, "count").is_none() && param(params, "offset").is_none() {
        controls.retain(|p| p["name"] != "count");
    }
    for (name, pin) in pins {
        controls.push(json!({"name":name,"valueUri":pin}));
    }
    controls
        .push(json!({"name":"used-codesystem","valueUri":format!("{SNOMED_SYSTEM}|{release}")}));
    if returned == 0 {
        expansion
            .as_object_mut()
            .expect("expansion object")
            .remove("contains");
    }
    let mut extensions = vec![];
    if !matches!(scope, Scope::Enumerated) && !flag(params, "excludePostCoordinated") {
        extensions.push(json!({"url":"http://hl7.org/fhir/StructureDefinition/valueset-unclosed","valueBoolean":true}));
        if matches!(scope, Scope::Whole) {
            extensions.push(json!({
                "url":"http://hl7.org/fhir/StructureDefinition/valueset-unclosed-reason",
                "valueString":format!("The code System '{SNOMED_SYSTEM}' has a grammar and so has infinite members")
            }));
        }
    }
    if let Some(members) = expansion.get_mut("contains").and_then(Value::as_array_mut) {
        use super::transient::properties;
        let mut inactive = false;
        for member in members.iter_mut().filter(|m| m["inactive"] == true) {
            inactive = true;
            member["extension"] =
                json!([properties::value("status", "valueCode", &json!("inactive"))]);
        }
        if inactive {
            extensions.push(properties::declaration(
                "status",
                "http://hl7.org/fhir/concept-properties#status",
            ));
        }
    }
    if !extensions.is_empty() {
        expansion["extension"] = Value::Array(extensions);
    }
    let provenance =
        crate::provenance::read_sqlite(conn).map_err(|e| FhirError::exception(e.to_string()))?;
    let fingerprint = provenance
        .as_ref()
        .and_then(|p| p.content_fingerprint.as_deref());
    let mut selectors: Vec<_> = params
        .iter()
        .filter(|(key, _)| {
            !matches!(
                key.as_str(),
                "count"
                    | "offset"
                    | "allowMaximumSizeExpansion"
                    | "includeDefinition"
                    | "activeOnly"
            )
        })
        .collect();
    selectors.sort_unstable();
    expansion["identifier"] = json!(identifier(&(
        "sct-installed-v1",
        release,
        fingerprint,
        definition,
        selectors,
        active_only,
        &expansion["total"]
    ))?);
    Ok(())
}

/// Content-addressed UUIDv8. Callers omit paging controls and timestamps so
/// pages of the same expansion share an identifier.
pub(super) fn identifier(inputs: &impl serde::Serialize) -> Result<String, FhirError> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::digest(
        serde_json::to_vec(inputs).map_err(|e| FhirError::exception(e.to_string()))?,
    );
    hash[6] = (hash[6] & 15) | 0x80;
    hash[8] = (hash[8] & 63) | 0x80;
    let hex = format!(
        "{:032x}",
        u128::from_be_bytes(hash[..16].try_into().expect("SHA-256 prefix"))
    );
    Ok(format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

#[cfg(test)]
mod tests {
    use crate::commands::serve::{pagination, parse_query, Args};
    use clap::Parser;

    #[test]
    fn operator_limits_bound_plain_pages_and_keep_enrichment_capped() {
        let options = Args::try_parse_from([
            "serve",
            "--snomed-page-size",
            "250",
            "--max-snomed-page-size",
            "3000",
        ])
        .unwrap()
        .expansion;
        let size = |query: &str| {
            let params = parse_query(query).unwrap();
            options
                .page_size(&params, pagination(&params).unwrap().0)
                .unwrap()
        };
        assert_eq!(size("allowMaximumSizeExpansion=false"), 250);
        assert_eq!(size("allowMaximumSizeExpansion=true"), 3000);
        assert_eq!(size("allowMaximumSizeExpansion=true&count=0"), 0);
        assert_eq!(size("allowMaximumSizeExpansion=true&count=9"), 9);
        assert_eq!(size("count=2147483647"), 3000);
        for param in [
            "property=ancestor",
            "includeDesignations=true",
            "designation=en",
        ] {
            assert_eq!(size(&format!("{param}&count=5000")), 1000);
        }
        for (key, bad) in [
            ("--max-snomed-page-size", "5001"),
            ("--snomed-page-size", "0"),
        ] {
            assert!(Args::try_parse_from(["serve", key, bad]).is_err());
        }
    }
}
