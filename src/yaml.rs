// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! YAML settings shared by the SDK, CLI and benchmark corpus.

pub(crate) fn parser_config() -> noyalib::ParserConfig {
    // Preserve numeric-looking text, literal `<<` keys and the full u64 range.
    // Never let a repeated key silently replace a sign-off or corpus field.
    noyalib::ParserConfig::serde_yaml_compat()
        .plain_scalar_strings(true)
        .duplicate_key_policy(noyalib::DuplicateKeyPolicy::Error)
}

#[cfg(feature = "cli")]
pub(crate) fn from_str<T: serde::de::DeserializeOwned + 'static>(text: &str) -> noyalib::Result<T> {
    noyalib::from_str_with_config(text, &parser_config())
}

/// Keep the existing `.codelist` front-matter style when saving edits.
pub(crate) fn to_string<T: serde::Serialize>(value: &T) -> noyalib::Result<String> {
    let mut yaml = noyalib::to_string(value)?;
    // The next line may be the codelist's closing `---`. Extra newlines
    // would change a final YAML block scalar with the keep indicator (`|+`).
    if !yaml.ends_with('\n') {
        yaml.push('\n');
    }
    Ok(yaml)
}

/// Quote string keys and values in CLI output. YAML 1.1 readers can interpret
/// plain `No`, `<<` and `2026-01-01` as a boolean, a merge key and a date.
/// Escaping multiline strings also keeps the CLI's final newline out of the data.
#[cfg(feature = "cli")]
pub(crate) fn to_portable_string<T: serde::Serialize>(value: &T) -> noyalib::Result<String> {
    let config = noyalib::SerializerConfig::new().quote_all(true);
    noyalib::to_string_with_config(value, &config)
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use super::*;

    #[test]
    fn portable_output_quotes_keys_dates_and_operators_and_escapes_tabs() {
        // Even noyalib's 1.1 preset accepts some plain scalars that PyYAML
        // retypes or rejects. Check the quoting as well as the decoded values.
        let value = serde_json::json!({
            "No": ["2026-01-01", "<<", "=", "Left\tright"],
            "false": {"on": "O'Brien", "12:30": "first\n\"'No\"\n\n"}
        });
        let yaml = to_portable_string(&value).unwrap();
        for text in ["No", "on", "12:30", "2026-01-01", "=", "<<"] {
            assert!(
                yaml.contains(&format!("'{text}'")) || yaml.contains(&format!("\"{text}\"")),
                "expected quoted {text} in {yaml}"
            );
        }
        assert!(yaml.contains(r#""Left\tright""#), "{yaml}");
        let decoded: serde_json::Value = noyalib::from_str(&yaml).unwrap();
        assert_eq!(decoded, value);
    }
}
