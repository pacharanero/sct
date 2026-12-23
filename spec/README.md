# Specifications

`spec/` is for durable design records: architecture, data contracts, rationale,
and future-facing plans that would still be useful if `sct` were reimplemented in
another language.

It is not the primary user documentation. User-facing command help belongs in
`docs/commands/` and the executable truth belongs in code and tests. When a spec
only repeats those sources, trim it or replace it with a link.

## Layout

- `spec.md` - project architecture and design principles.
- `roadmap.md` - current product direction and open work.
- `research-publication.md` - proposed studies, publication criteria and reader feedback (`R123`, deferred).
- [queries.md](queries.md) - open decisions for the maintainer.
- [nightly.md](nightly.md) - PR triage, assigned work and the monthly house-style audit.
- `foundation-transition.md` - approved Foundation adoption, service inventory and human-led transfer gates; current governance is in the root `GOVERNANCE.md`.
- `commands/<name>.md` - command-specific design records and contracts.
- `cross-terminology-mapping.md` - cross-command map/history model and DMWB
  replacement rationale.
- `ecl.md`, `sct-ql-spec.md` - query language design.
- [scg.md](scg.md) - Compositional Grammar parsing, formatting and the limits of offline checks.
- [owl.md](owl.md) - stated axioms, RF2 member storage and the supported OWL functional syntax.
- `commands/fst.md` - FST lexical index design and benchmark record.
- `path-resolution.md` - shared path/config discovery contract.
- `output-boundaries.md` - data-versus-syntax contracts and command audit.
- `sdk.md` - Rust SDK, Python bindings, WebAssembly, docs, and licensing plan.
- `gui.md` - clinical knowledge atlas product direction, Playwright feedback loop,
  accessibility criteria, and staged GUI build roadmap.
- `marimo-snomed-notebook.md` - relocation record for the external
  [`sct-marimo`](https://github.com/pacharanero/sct-marimo) workbench project.
- `lens.md` - `sct-lens` system-wide terminology lookup: sibling-crate architecture,
  OS-integration plan, and staged `LENS-1`-`LENS-4` build roadmap.
- `library-rs.md` - compatibility pointer to the superseding SDK plan.
- `bench.md` - current Bash benchmark suite contract and migration baseline.
- `benchmark-runner.md` - typed benchmark runner architecture, evidence contract,
  fairness rules, and staged migration plan.
- `fhir-conformance.md` - independent FHIR/ECL evidence sources, pinned baselines,
  licensing boundary, honest claim language, and the staged `R17` programme.
- `cite.md` - implemented `sct cite` source/derived-artefact/software citation model, text/BibTeX/CSL-JSON output, and evidence limits.
- `ods-inspired-assurance.md` - reproducibility-identity, named-guarantee
  hostile-environment testing, and checkable ECL-explanation proposals drawn
  from reviewing Oli Evans's `ods`; staged `R98`-`R100`.
- `named-guarantees.md` - `R99-inventory`: five user-visible guarantees indexed
  against their specs and tests, with the enforcement gaps listed.
- `deployment.md` - self-hosting `sct serve` with Docker Compose: TRUD
  bootstrap, a Caddy TLS service, and the env-var interface.

## Maintenance Rules

- Keep command-specific implementation plans under `spec/commands/`.
- Keep cross-cutting models at the root.
- Prefer links to `docs/commands/` for usage examples once a command has shipped.
- Keep design rationale that is not obvious from the final code.
- Remove resolved open-question files when they contain no live questions.
