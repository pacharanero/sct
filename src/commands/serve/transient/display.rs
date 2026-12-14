// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Display diagnostics distinguish unavailable translations from wrong text.
use super::*;

impl System<'_> {
    pub(super) fn display_issue(
        &self,
        concept: &Value,
        chosen: (&str, &str),
        given: &str,
        language: Option<&str>,
        lenient: bool,
        path: &str,
    ) -> Option<Value> {
        let (display, tag) = chosen;
        let allowed = |lang: &str| {
            lang == "und"
                || language
                    .is_none_or(|list| list.split(',').any(|p| language_matches(p.trim(), lang)))
        };
        let matches = |lang: &str| {
            if allowed(tag) {
                allowed(lang)
            } else {
                lang.eq_ignore_ascii_case(self.language)
            }
        };
        let primary = concept["display"]
            .as_str()
            .map(|text| (text, self.language, true));
        let labels = primary
            .into_iter()
            .chain(self.values(concept, "designation").filter_map(|d| {
                Some((
                    d["value"].as_str()?,
                    d["language"].as_str().unwrap_or(self.language),
                    d.get("use").is_none(),
                ))
            }));
        let mut valid = false;
        let mut options = Vec::new();
        let mut size = 0;
        let mut truncated = false;
        for (text, lang, general) in labels {
            if !matches(lang) {
                continue;
            }
            if given == text {
                valid = true;
                break;
            }
            // A use-specific synonym is not a recommended general display.
            if !general {
                continue;
            }
            // Bound the amount of shared text copied into each batch item.
            size += text.len() + lang.len();
            if options.len() >= 10 || size > 4096 {
                truncated = true;
                continue;
            }
            options.push(label(text, lang));
        }
        if valid && allowed(tag) {
            return None;
        }
        let system = self.system;
        let code = concept["code"].as_str()?;
        if !valid && allowed(tag) {
            if let Some(status) = self
                .all_values(concept, "designation")
                .filter(|d| {
                    d["value"] == given && allowed(d["language"].as_str().unwrap_or(self.language))
                })
                .find_map(resource_status)
            {
                return Some(issue("warning","invalid","display-comment","INACTIVE_DISPLAY_FOUND",&format!("{path}display"),format!("'{given}' is no longer considered a correct display for code '{code}' (status = {status}). The correct display is one of \"{display}\".")));
            }
        }
        let requested = language.unwrap_or("--");
        let prefix = format!("Wrong Display Name '{given}' for {system}#{code}.");
        let (id, text) = if valid {
            ("NO_VALID_DISPLAY_FOUND_NONE_FOR_LANG_OK",format!("There are no valid display names found for the code {system}#{code} for language(s) '{requested}'. The display is '{given}' which is a valid display for the default language"))
        } else if !allowed(tag) {
            ("NO_VALID_DISPLAY_FOUND_NONE_FOR_LANG_ERR",format!("{prefix} There are no valid display names found for language(s) '{requested}'. Default display is '{display}'"))
        } else {
            let id = if given.split_whitespace().eq(display.split_whitespace()) {
                "Display_Name_WS_for__should_be_one_of__instead_of"
            } else {
                "Display_Name_for__should_be_one_of__instead_of"
            };
            let choices = if truncated || options.len() < 2 {
                label(display, tag)
            } else {
                format!("one of {} choices: {}", options.len(), options.join(" or "))
            };
            (
                id,
                format!("{prefix} Valid display is {choices} (for the language(s) '{requested}')"),
            )
        };
        let severity = if valid {
            "information"
        } else if lenient {
            "warning"
        } else {
            "error"
        };
        Some(issue(
            severity,
            "invalid",
            "invalid-display",
            id,
            &format!("{path}display"),
            text,
        ))
    }
}

fn label(text: &str, lang: &str) -> String {
    if lang == "und" {
        format!("'{text}'")
    } else {
        format!("'{text}' ({lang})")
    }
}
