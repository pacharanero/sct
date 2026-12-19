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

pub(crate) fn to_string<T: serde::Serialize>(value: &T) -> noyalib::Result<String> {
    let mut yaml = noyalib::to_string(value)?;
    // The next line may be the codelist's closing `---`. Extra newlines
    // would change a final YAML block scalar with the keep indicator (`|+`).
    if !yaml.ends_with('\n') {
        yaml.push('\n');
    }
    Ok(yaml)
}
