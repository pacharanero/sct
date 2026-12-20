// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Calendar dates and UTC timestamps shared by artefacts, reports and FHIR.

use time::macros::format_description;
use time::{Date, UtcDateTime};

/// A complete YYYY-MM-DD date, without a time, offset or signed year.
pub(crate) fn parse_date(value: &str) -> Option<Date> {
    if value.len() != 10 {
        return None;
    }
    Date::parse(value, format_description!("[year]-[month]-[day]")).ok()
}

pub(crate) fn timestamp() -> String {
    format_timestamp(UtcDateTime::now())
}

/// Keep the original RFC 3339 spelling: explicit UTC offset and the shortest
/// whole group of milliseconds, microseconds or nanoseconds without rounding.
fn format_timestamp(utc: UtcDateTime) -> String {
    let (hour, minute, second, nanos) = utc.as_hms_nano();
    let fraction = match nanos {
        0 => String::new(),
        n if n.is_multiple_of(1_000_000) => format!(".{:03}", n / 1_000_000),
        n if n.is_multiple_of(1_000) => format!(".{:06}", n / 1_000),
        n => format!(".{n:09}"),
    };
    format!(
        "{}T{hour:02}:{minute:02}:{second:02}{fraction}+00:00",
        utc.date()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::utc_datetime;

    #[test]
    fn utc_timestamp_preserves_fraction_groups_and_offset() {
        let utc = utc_datetime!(2024-02-29 03:04:05);
        for (nanos, expected) in [
            (0, "2024-02-29T03:04:05+00:00"),
            (1_000_000, "2024-02-29T03:04:05.001+00:00"),
            (120_000_000, "2024-02-29T03:04:05.120+00:00"),
            (123_400_000, "2024-02-29T03:04:05.123400+00:00"),
            (123_456_700, "2024-02-29T03:04:05.123456700+00:00"),
            (1, "2024-02-29T03:04:05.000000001+00:00"),
        ] {
            assert_eq!(
                format_timestamp(utc.replace_nanosecond(nanos).unwrap()),
                expected
            );
        }
    }
}
