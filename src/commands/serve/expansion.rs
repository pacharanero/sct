// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Operator limits for direct SNOMED expansion requests.
use super::{
    flag, pagination_usize, param, FhirError, DEFAULT_EXPANSION_COUNT, MAX_EXPANSION_COUNT,
};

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
