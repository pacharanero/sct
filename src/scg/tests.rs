// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

fn round_trip(input: &str) -> Expression {
    let parsed = parse(input).unwrap();
    assert_eq!(parse(&parsed.pretty()).unwrap(), parsed);
    assert_eq!(parse(&parsed.compact()).unwrap(), parsed);
    assert!(parsed.compact().len() <= input.len());
    parsed
}

#[test]
fn published_examples_keep_focus_and_group_boundaries() {
    // SNOMED International, Compositional Grammar Specification §§6.3-6.4.
    // See spec/scg.md. Use identifiers only for the two procedure sites.
    let hip = round_trip("182201002 |Hip joint| : 272741003 |Laterality| = 24028007 |Right|");
    assert_eq!(hip.definition_status(), None);
    assert_eq!(
        hip.pretty(),
        "182201002 |Hip joint| :\n  272741003 |Laterality| = 24028007 |Right|"
    );
    let conjoined = round_trip("119189000 + 312845000 : 272741003 = 7771000");
    assert_eq!(conjoined.body().focus.len(), 2);
    assert_eq!(conjoined.compact(), "119189000+312845000:272741003=7771000");

    let procedure = round_trip(
        "71388002: {260686004=129304002,405813007=15497006},
                   {260686004=129304002,405813007=31435000}",
    );
    assert!(procedure.body().ungrouped.is_empty());
    assert_eq!(procedure.body().groups.len(), 2);
    assert_eq!(
        procedure.compact(),
        "71388002:{260686004=129304002,405813007=15497006}{260686004=129304002,405813007=31435000}"
    );
}

#[test]
fn nested_values_keep_their_own_refinements_and_status_stays_outermost() {
    let parsed = round_trip(
        "\t<<< 404684003:116676008=55641003 {363698007=(182201002:272741003=24028007)}\r\n",
    );
    assert_eq!(
        parsed.definition_status(),
        Some(DefinitionStatus::SubtypeOf)
    );
    assert_eq!(parsed.body().ungrouped.len(), 1);
    assert_eq!(
        parsed.pretty(),
        "<<< 404684003 :
  116676008 = 55641003,
  {
    363698007 = (
      182201002 :
        272741003 = 24028007
    )
  }"
    );
    assert_ne!(round_trip("===22298006"), round_trip("22298006"));
    assert_ne!(
        round_trip("404684003:363698007=(74281007)"),
        round_trip("404684003:363698007=74281007")
    );
}

#[test]
fn concrete_values_preserve_precision_escapes_and_delimiters() {
    // Synthetic values exercise grammar only, independent of any MRCM.
    let parsed = round_trip(
        r#"=== 22298006 |  α  + 46635009: {=}  | :
        363698007 = #+9007199254740993.0100, 363698007 = #-0,
        363698007 = "a\"\\|},363698007=74281007{ ☃ ", 363698007 = tRuE, 363698007 = False"#,
    );
    assert_eq!(
        parsed.definition_status(),
        Some(DefinitionStatus::EquivalentTo)
    );
    let body = parsed.body();
    assert_eq!(body.focus.len(), 1);
    assert_eq!(body.focus[0].term.as_deref(), Some("α  + 46635009: {=}"));
    assert!(body.groups.is_empty());
    assert_eq!(body.ungrouped.len(), 5);
    assert_eq!(
        body.ungrouped[0].value,
        Value::Number("+9007199254740993.0100".into())
    );
    assert_eq!(body.ungrouped[1].value, Value::Number("-0".into()));
    assert_eq!(
        body.ungrouped[2].value,
        Value::String("a\"\\|},363698007=74281007{ ☃ ".into())
    );
    assert_eq!(body.ungrouped[3].value, Value::Boolean(true));
    assert_eq!(body.ungrouped[4].value, Value::Boolean(false));
}

#[test]
fn checks_every_identifier_including_nested_references() {
    for id in ["123008", "123456789012345009", "123456789012345107"] {
        assert_eq!(round_trip(id).body().focus[0].id, id);
    }
    // Check-digit-valid description, relationship and leading-zero identifiers.
    for id in ["123012", "123020", "0123006"] {
        assert!(crate::sctid::is_valid_sctid(id));
        assert!(parse(id).is_err());
    }
    for bad in ["22298007", "1234567890123456003", "１２３００８", "12 3008"] {
        assert!(parse(bad).is_err());
        assert!(parse(&format!("404684003:{bad}=74281007")).is_err());
        assert!(parse(&format!("404684003:363698007=({bad})")).is_err());
    }
}

#[test]
fn refuses_incomplete_or_ambiguous_input_without_echoing_data() {
    for input in [
        "",
        "===",
        "<<22298006",
        "22298006+",
        "22298006:",
        "22298006 46635009",
        "22298006 | |",
        "22298006 |term",
        "22298006||",
        "22298006 |a\tb|",
        "22298006 |a\nb|",
        "22298006 |a\u{2028}b|",
        "22298006 |a| |b|",
        "404684003:{}",
        "404684003:{363698007=74281007",
        "404684003:363698007=74281007,",
        "404684003:{363698007=74281007},116676008=55641003",
        "404684003:363698007=74281007 116676008=55641003",
        "404684003:363698007=(===74281007)",
        "404684003:363698007=(74281007",
        "404684003:363698007=*",
        "404684003:363698007=74281007 OR 55641003",
    ] {
        assert!(parse(input).is_err(), "{input:?}");
    }
    for value in [
        "#",
        "#.",
        "#1.",
        "#.5",
        "# 1",
        "#+ 1",
        "#01",
        "#1e2",
        "TRUE1",
        "YES",
        "\"\"",
        "\"unclosed",
        "\"\\n\"",
        "\"a\nb\"",
        "\"\u{1b}[0m\"",
        "\"a\u{2029}b\"",
    ] {
        assert!(
            parse(&format!("404684003:363698007={value}")).is_err(),
            "{value:?}"
        );
    }
    let prefix = "22298006 |é| ";
    let error = parse(&format!("{prefix}private")).unwrap_err();
    assert_eq!(error.offset, prefix.len());
    assert!(!error.to_string().contains("private"));
}

#[test]
fn input_and_recursion_limits_are_inclusive() {
    let at_limit = format!("22298006|{}|", "é".repeat((MAX_BYTES - 10) / 2));
    assert_eq!(at_limit.len(), MAX_BYTES);
    assert_eq!(parse(&at_limit).unwrap().compact(), at_limit);
    assert!(parse(&format!("{at_limit} ")).is_err());
    let nested = |n| {
        format!(
            "{}74281007{}",
            "404684003:363698007=(".repeat(n),
            ")".repeat(n)
        )
    };
    round_trip(&nested(MAX_DEPTH));
    assert!(parse(&nested(MAX_DEPTH + 1)).is_err());
}
