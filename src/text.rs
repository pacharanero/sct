// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Input decoding and output-context encoding. Stored and structured values remain unchanged.

/// Remove the UTF-8 byte order marks that Windows tools put at the start of text.
/// `str::trim` keeps them because U+FEFF is not whitespace.
///
/// Call this on each line of line-oriented input, since joining files leaves
/// marks in the middle of a stream.
pub(crate) fn strip_bom(value: &str) -> &str {
    value.trim_start_matches('\u{feff}')
}

/// Keep the original prefix for byte offsets and edits to an existing file.
#[cfg(feature = "cli")]
pub(crate) fn split_bom(value: &str) -> (&str, &str) {
    value.split_at(value.len() - strip_bom(value).len())
}

pub(crate) fn single_line(value: &str) -> std::borrow::Cow<'_, str> {
    let unsafe_char = |c: char| c.is_control() || (c.is_whitespace() && c != ' ');
    if value.chars().any(unsafe_char) {
        std::borrow::Cow::Owned(
            value
                .chars()
                .map(|c| if unsafe_char(c) { ' ' } else { c })
                .collect(),
        )
    } else {
        std::borrow::Cow::Borrowed(value)
    }
}

/// Plain display text for Markdown headings, prose and table cells, not code spans.
#[cfg(feature = "cli")]
pub(crate) fn markdown_text(value: &str) -> String {
    let mut out = String::new();
    for (i, word) in single_line(value).split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        for ch in word.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                ch if ch.is_ascii_punctuation() => {
                    out.push('\\');
                    out.push(ch);
                }
                ch => out.push(ch),
            }
        }
    }
    out
}
