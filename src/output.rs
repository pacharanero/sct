// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The standard `--format text|json|yaml` output selector, honoured across
//! commands (see `~/code/house-style/rust-cli.md`: "data on stdout ... a global
//! `--format text|json[|yaml]` enum, honoured by every command. Text by default
//! for humans; json for scripts and agents").
//!
//! Commands that also let the user tune the *human* line rendering use a
//! separate `--template` flag (see [`crate::format`]); `--format` is reserved
//! for choosing between text and the structured machine formats.

use clap::ValueEnum;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Human-readable text (default).
    #[default]
    Text,
    /// Pretty JSON.
    Json,
    /// YAML with quoted strings for YAML 1.1 and 1.2 readers.
    #[value(alias = "yml")]
    Yaml,
}

impl OutputFormat {
    /// Honour a deprecated `--json` boolean: when set, force [`Json`](Self::Json)
    /// and print a one-line stderr deprecation note; otherwise return `self`.
    /// Lets commands migrate from a `--json` flag to `--format` without breaking
    /// existing invocations.
    pub fn or_json_flag(self, json: bool) -> Self {
        if json {
            eprintln!("warning: --json is deprecated; use --format json");
            Self::Json
        } else {
            self
        }
    }

    /// Whether this is one of the structured (machine-readable) formats.
    pub fn is_structured(self) -> bool {
        matches!(self, Self::Json | Self::Yaml)
    }

    /// Serialise `value` without a trailing newline for the structured formats,
    /// or return `None` for [`Text`](Self::Text) so the caller can render it.
    pub fn render<T: serde::Serialize>(self, value: &T) -> anyhow::Result<Option<String>> {
        Ok(match self {
            Self::Text => None,
            Self::Json => Some(serde_json::to_string_pretty(value)?),
            Self::Yaml => Some(crate::yaml::to_portable_string(value)?),
        })
    }

    /// Print `value` for the structured formats and return `true`; return `false`
    /// (printing nothing) for [`Text`](Self::Text), so callers can fall through to
    /// their human rendering:
    ///
    /// ```ignore
    /// if !format.print(&data)? {
    ///     // ... human-readable output ...
    /// }
    /// ```
    pub fn print<T: serde::Serialize>(self, value: &T) -> anyhow::Result<bool> {
        match self.render(value)? {
            Some(s) => {
                println!("{s}");
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_keeps_text_distinct_from_numbers_booleans_and_nulls() {
        let value = serde_json::json!({
            "id": "22298006",
            "text": [
                "001", "true", "null", "1e3", "2026-01-01", "", "a:\tb\r\n# c",
                "Yes", "No", "ON", "off", "12:30", "010", "1_000", "0b1_0", ".NaN"
            ],
            "values": [true, null, 123, u64::MAX, 0.25]
        });
        let yaml = OutputFormat::Yaml.render(&value).unwrap().unwrap();
        for version in [noyalib::YamlVersion::V1_1, noyalib::YamlVersion::V1_2] {
            let config = crate::yaml::parser_config().version(version);
            let decoded: serde_json::Value = noyalib::from_str_with_config(&yaml, &config).unwrap();
            assert_eq!(decoded, value, "{version:?}");
        }
    }
}
