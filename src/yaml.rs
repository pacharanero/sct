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

/// Serialise `.codelist` front-matter. Command output uses [`to_portable_string`].
pub(crate) fn to_string<T: serde::Serialize>(value: &T) -> noyalib::Result<String> {
    let mut yaml = noyalib::to_string(value)?;
    // The next line may be the codelist's closing `---`. Extra newlines
    // would change a final YAML block scalar with the keep indicator (`|+`).
    if !yaml.ends_with('\n') {
        yaml.push('\n');
    }
    Ok(yaml)
}

/// Serialise command output so YAML 1.1 readers, including PyYAML, also keep
/// every string as text. `noyalib` follows YAML 1.2 and leaves `No`, `<<` and
/// `2026-01-01` unquoted; a 1.1 reader turns them into `false`, a merge key
/// and a date.
#[cfg(feature = "cli")]
pub(crate) fn to_portable_string<T: serde::Serialize>(value: &T) -> noyalib::Result<String> {
    let value = noyalib::to_value(value)?;
    let yaml = to_string(&value)?;
    if !contains_ambiguous(&value) {
        return Ok(yaml);
    }
    // `noyalib` can quote every string or none, not a chosen few. A leading
    // apostrophe forces double quotes, so prefix the ambiguous strings and
    // strip the prefix afterwards. Lengthen it until no other text contains it.
    let mut marker = String::from("'");
    while yaml.contains(&format!("\"{marker}")) {
        marker.push('\'');
    }
    let marked = to_string(&mark_ambiguous(value, &marker))?;
    Ok(marked.replace(&format!("\"{marker}"), "\""))
}

#[cfg(feature = "cli")]
fn contains_ambiguous(value: &noyalib::Value) -> bool {
    use noyalib::Value;
    match value {
        Value::String(text) => is_ambiguous(text),
        Value::Sequence(items) => items.iter().any(contains_ambiguous),
        Value::Mapping(map) => map
            .iter()
            .any(|(key, value)| is_ambiguous(key) || contains_ambiguous(value)),
        _ => false,
    }
}

#[cfg(feature = "cli")]
fn mark_ambiguous(value: noyalib::Value, marker: &str) -> noyalib::Value {
    use noyalib::Value;
    let mark = |text: String| {
        if is_ambiguous(&text) {
            format!("{marker}{text}")
        } else {
            text
        }
    };
    match value {
        Value::String(text) => Value::String(mark(text)),
        Value::Sequence(items) => Value::Sequence(
            items
                .into_iter()
                .map(|item| mark_ambiguous(item, marker))
                .collect(),
        ),
        Value::Mapping(map) => {
            let mut marked = noyalib::Mapping::with_capacity(map.len());
            for (key, value) in map.into_inner() {
                marked.insert(mark(key), mark_ambiguous(value, marker));
            }
            Value::Mapping(marked)
        }
        other => other,
    }
}

/// Whether a YAML 1.1 reader could give this plain scalar a non-string type,
/// or, as PyYAML does for a tab inside a line, refuse to read it at all. The
/// number and date check is deliberately broad: unnecessary quotes are harmless,
/// while a missed form changes the value.
#[cfg(feature = "cli")]
fn is_ambiguous(text: &str) -> bool {
    if matches!(text, "<<" | "=")
        || (text.contains('\t') && !text.contains('\n'))
        || ["y", "yes", "n", "no", "on", "off", "true", "false", "null"]
            .iter()
            .any(|word| text.eq_ignore_ascii_case(word))
    {
        return true;
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if [".inf", ".nan"]
        .iter()
        .any(|word| unsigned.eq_ignore_ascii_case(word))
    {
        return true;
    }
    // Integers, floats, base 60 (`12:30`), digit separators and timestamps.
    unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && unsigned.contains(|c: char| c.is_ascii_digit())
        && unsigned
            .chars()
            .all(|c| c.is_ascii_hexdigit() || "xoTtZ_.:+- ".contains(c))
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use super::*;

    #[test]
    fn portable_output_quotes_every_string_a_yaml_1_1_reader_would_retype() {
        for text in [
            "Yes",
            "No",
            "NO",
            "y",
            "N",
            "on",
            "Off",
            "true",
            "Null",
            "<<",
            "=",
            "2026-01-01",
            "2026-1-1 12:30:00 +1",
            "2026-01-01T00:00:00Z",
            "12:30",
            "1_000",
            "+1_0.5",
            "010",
            "0x1F",
            "0b1_0",
            "1e3",
            ".5",
            "-.inf",
            ".NaN",
            "22298006",
        ] {
            assert_eq!(
                to_portable_string(&[text]).unwrap(),
                format!("- \"{text}\"\n"),
                "{text}"
            );
            let key = std::collections::BTreeMap::from([(text, 1)]);
            assert_eq!(
                to_portable_string(&key).unwrap(),
                format!("\"{text}\": 1\n"),
                "{text}"
            );
        }
    }

    #[test]
    fn portable_output_escapes_a_tab_that_pyyaml_refuses_unquoted() {
        assert_eq!(
            to_portable_string(&["Left\tright"]).unwrap(),
            "- \"Left\\tright\"\n"
        );
    }

    #[test]
    fn portable_output_leaves_other_values_as_the_plain_writer_renders_them() {
        let value = serde_json::json!({
            "term": "Myocardial infarction", "ecl": "<<73211009", "grade": "No abnormality",
            "text": "a\n'No'\n\"'No\"\n", "values": [true, null, 123, u64::MAX, 0.25]
        });
        assert_eq!(
            to_portable_string(&value).unwrap(),
            to_string(&value).unwrap()
        );
    }

    #[test]
    fn portable_output_never_alters_text_that_resembles_the_marker() {
        let value = serde_json::json!({
            "No": "No", "'No": "'No", "''No": "''No",
            "block": "first\n\"'No\"\n\"'''Yes\"\n",
            "nested": [["<<", "'<<"], {"on": "\"'on"}]
        });
        let yaml = to_portable_string(&value).unwrap();
        assert!(yaml.contains("\"No\": \"No\"\n"), "{yaml}");
        assert_eq!(from_str::<serde_json::Value>(&yaml).unwrap(), value);
    }
}
