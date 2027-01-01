# sct scg

Use `sct scg` to see how the attributes of one SNOMED CT expression are grouped. It reads [SNOMED CT Compositional Grammar (SCG)](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-compositional-grammar-specification) without opening a database or contacting a server.

```sh
sct scg '404684003 |Clinical finding|:{363698007 |Finding site|=74281007,116676008=55641003}'
```

```text
404684003 |Clinical finding| :
  {
    363698007 |Finding site| = 74281007,
    116676008 = 55641003
  }
```

Here the braces put the finding site and associated morphology in the same group. The formatter keeps the identifiers, annotations, order and group boundaries you supplied.

**Terms are unverified.** The parser checks the syntax, concept partitions and check digits. A plausible label can still be attached to the wrong identifier. Success says nothing about the active release, the concept model or the clinical meaning.

## Read from stdin

Pass `-` to read one complete expression, which may span several lines. Use `--compact` to put it on one line:

```sh
sct scg '182201002 |Hip joint| : 272741003 = 24028007 |Right|' | sct scg - --compact
```

```text
182201002|Hip joint|:272741003=24028007|Right|
```

The input limit is 64 KiB of UTF-8 including whitespace, with up to 16 levels of nested expressions. Indenting a large expression can take it over that input limit. Terms and quoted values must fit on one line and contain no control characters. A parse error gives a zero-based byte offset on stderr and leaves stdout empty. On stdin, a leading byte order mark counts towards the limit and the offset, but the parser skips it.

## Inspect the tree

`--format json` and `--format yaml` return the same tree. For example, extract the identifier of the first attribute value in the first group:

```sh
sct scg '404684003:{363698007=74281007,116676008=55641003}' -f json |
  jq -r '.groups[0][0].value.id'
```

This prints `74281007`. Each attribute has a `name`, a `kind` (`concept`, `nested`, `number`, `string` or `boolean`) and a `value`. Identifiers and concrete numbers are strings so a consumer can preserve every digit. `--compact` applies only to text output.

Use [`sct ecl expand`](ecl.md) to find concepts matching a constraint. The [FHIR server](serve.md#post-coordinated-expression-membership) checks membership for a smaller set of post-coordinated expressions against an installed release.
