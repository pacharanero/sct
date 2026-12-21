# SNOMED CT Compositional Grammar

`sct_rs::scg::parse` reads one expression without a release, including in builds without default features (`R28`). [`sct scg`](../docs/commands/scg.md) renders that tree. The [FHIR membership evaluator](ecl.md#post-coordinated-codings) checks the tree against its own narrower profile before deciding membership. ECL constraints have a separate grammar and parser.

## Supported syntax

The reference is SNOMED International's [normative syntax](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-compositional-grammar-specification/design/5-syntax-specification). One or more focus concepts may have ungrouped attributes followed by groups, or groups alone. An explicit definition status (`===` or `<<<`) belongs only to the outer expression. A value can be a concept, a parenthesised subexpression, a signed integer or decimal with `#`, a quoted string or a boolean.

- Check every concept reference, including attribute names and nested values. Require 6-18 ASCII digits, a non-zero first digit, partition `00` or `10` and a valid Verhoeff check digit. Checking that a term belongs to its concept requires release data.
- Limit input to 65,536 UTF-8 bytes including whitespace and 16 nested values. The byte limit bounds flat lists. Only parenthesised values recurse. Consume the entire input before returning a result.
- Accept space, tab, CR and LF between tokens and as padding inside `|term|`. Keep internal spaces. For single-line output, reject controls and Unicode line and paragraph separators in terms and quoted strings. This excludes the tabs and line breaks that the grammar permits inside quoted values. Only `\"` and `\\` are string escapes.

## Formatting contract

Only parsed expressions can be rendered as SCG. Preserve order, repeated attributes, explicit braces, parentheses, annotations and the distinction between an omitted status and `===`. Formatting performs no classification or model-based regrouping. Print booleans in upper case. Preserve the sign and decimal scale of numbers as text. Quote strings again from their decoded values.

Compact output omits optional separators before groups and never exceeds the input length. Indented output adds commas before subsequent groups and two spaces per level. Both forms parse back to the same tree within the input limit. JSON and YAML distinguish `focus`, `ungrouped` and `groups` at each level. `definition_status` is `null`, `equivalent_to` or `subtype_of`.

`src/scg/tests.rs` checks [refinements](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-compositional-grammar-specification/examples/6.3-expression-with-refinements) and [grouping](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-compositional-grammar-specification/examples/6.4-expressions-with-attribute-groups) from the specification alongside synthetic boundary cases. SNOMED CT identifiers and terms remain subject to SNOMED International's licence.
