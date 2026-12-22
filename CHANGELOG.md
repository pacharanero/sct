# Changelog

All notable changes to `sct` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Releases are grouped from commit messages by [git-cliff](https://git-cliff.org).

## [0.32.0] - 2026-12-22

### Bug fixes

- **yaml**: Replace unsafe-libyaml and use sdk::SignoffValue for codelist reviews **[breaking]** ([a480765](https://github.com/pacharanero/sct/commit/a480765791a2f68dbc503be95448102e35fc32d0))

- **serve**: Accept FHIR's general _format parameter on operations ([6cb54fd](https://github.com/pacharanero/sct/commit/6cb54fd01a92030d75e361fb1883b270648cf5af))

- **serve**: Honour _format before Accept on every FHIR route ([12d69f0](https://github.com/pacharanero/sct/commit/12d69f0972f2bddc5a900feb0cb6bb7f0d72e378))

- **mcp**: Finish accepted JSON lines when rmcp drops a send ([cc8c41e](https://github.com/pacharanero/sct/commit/cc8c41e4807212ad77bd2e48b58778decb0296d3))

- **scg**: Check the stdin size limit before decoding UTF-8 ([7727b58](https://github.com/pacharanero/sct/commit/7727b58ff3a0c75e868fcbc46382b225bde40f3a))

### CI

- Use the Ubuntu runner tools for both FHIR gates ([0ed1d56](https://github.com/pacharanero/sct/commit/0ed1d5697248a7a18c60e9f87945452ba1c86fdd))

### CI / dependencies

- **deps**: Replace direct chrono use with time (R122) ([722d93a](https://github.com/pacharanero/sct/commit/722d93a4f5d4d922a2b7e71f44aa240f8bc0dc90))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 3 updates ([9978c77](https://github.com/pacharanero/sct/commit/9978c775e31a4c732aee2d165d84325b0299481c))

- **deps**: Bump taiki-e/install-action ([912bb77](https://github.com/pacharanero/sct/commit/912bb77a793dfa107bbb7781e03e60cc1154373c))

- **deps**: Bump rusqlite from 0.43.0 to 0.44.0 ([781e7e5](https://github.com/pacharanero/sct/commit/781e7e54ee3bc5052806513865ae4e518b0e80fe))

- **deps**: Align Python and downstream Rust builds with rusqlite 0.44 **[breaking]** ([96f2832](https://github.com/pacharanero/sct/commit/96f2832f5a99023da1d39a853945bfc050b83dc7))

### Chores

- Keep tool attribution out of agent commits and PRs ([0d3c7c0](https://github.com/pacharanero/sct/commit/0d3c7c05c612930d355692b08a7c1ca2f3413037))

- Point the package homepage at the docs site ([3c7c2fa](https://github.com/pacharanero/sct/commit/3c7c2fadf43463302d3f4402f899e6697668bc8f))

### Documentation

- **roadmap**: Narrow remaining work after v0.31.0 ([28e4096](https://github.com/pacharanero/sct/commit/28e40969f9550c5828c7d155d601690b732dfd58))

- **fhir**: Show v0.31.0 interoperability results and link HL7 fragment question ([9e04fdf](https://github.com/pacharanero/sct/commit/9e04fdf20ac6f4c365efdb53fbfb056e561f20d4))

- Separate copyable commands from terminal output ([59be097](https://github.com/pacharanero/sct/commit/59be0971cb974d59e46a0ea112fd91f3dd17ca29))

- **search**: Compare four hybrid profiles and record the synonym pilot (R15) ([b40611f](https://github.com/pacharanero/sct/commit/b40611fb39cb2a15680cc5468814bf3b2c841a05))

- **roadmap**: Defer eight research articles and record feedback routes (R123) ([57247c4](https://github.com/pacharanero/sct/commit/57247c42b0589a6a1404728ab06c01138c9437cb))

- **sdk**: Plan local browser search and licensed file import (R3) ([a7a19c6](https://github.com/pacharanero/sct/commit/a7a19c610b880a4622cccb7204bee8c8ea677988))

- **sdk**: Define browser playground acceptance checks (R3) ([5000d6b](https://github.com/pacharanero/sct/commit/5000d6b193f7eb53bd8350c85e85c5cbac5258f8))

- **bench**: Distinguish Qwen input variation from exact-term promotion ([10fb81e](https://github.com/pacharanero/sct/commit/10fb81ed4de3d1eb49ab48f771f6eb2b5a7339f5))

- **nightly**: Let the bot implement one eligible task when the queue is empty ([1a8fcc5](https://github.com/pacharanero/sct/commit/1a8fcc53e2fc99a09e493cb751b887c9d9ab83b1))

- **nightly**: Allow the assigned Claude branch and limit footer edits ([6938689](https://github.com/pacharanero/sct/commit/693868904e8d7af76ec376e9afa4eca546423451))

- Guide readers from installation to a local SNOMED CT search ([19e3780](https://github.com/pacharanero/sct/commit/19e3780431386603c05acc589ca4c879f8dbec48))

- Move the autocomplete demo after the RF2 to NDJSON build ([fa75575](https://github.com/pacharanero/sct/commit/fa75575ece8956f97ec0e9cc1709f1b9e6cb7357))

### Features

- **serve**: Read, search and select local R4 ConceptMaps (R17f) ([ffeed57](https://github.com/pacharanero/sct/commit/ffeed57d0deb59f8fc883f65a328bff03acce6fe))

- **serve**: Declare verified R4 terminology interactions and CodeSystem inputs ([31c7643](https://github.com/pacharanero/sct/commit/31c764313488f022af790cf37f20d49873b9943b))

- **bench**: Measure exact-term controls alongside clinical search cases (R14/R15) ([de848f6](https://github.com/pacharanero/sct/commit/de848f60147ea219e33897b58a849652383a8646))

- **search**: Prefer unique active exact terms on request (R14) ([dad17ff](https://github.com/pacharanero/sct/commit/dad17ffab7ed3ceba2269d580c118fa967c6bc8a))

- **codelist**: Add a batch of SCTIDs with individual TSV comments ([be1fdfa](https://github.com/pacharanero/sct/commit/be1fdfae5b62626a374a66131e579f6c5eeeb65e))

- **scg**: Parse and format SNOMED CT expressions offline (R28) ([a1eb160](https://github.com/pacharanero/sct/commit/a1eb1606f1974ea1290f52968f466645544f2742))

### Other

- Merge pull request #214 from pacharanero/feat/fhir-r4-conceptmap-read-search

feat(serve): add FHIR R4 ConceptMap read and search (R17f) ([7445d81](https://github.com/pacharanero/sct/commit/7445d81ba3fa6d77c81e706b00bb93c5c35c4c19))

- Merge pull request #215 from pacharanero/chore/no-tool-attribution

chore: keep tool attribution out of agent commits and PRs ([38b646f](https://github.com/pacharanero/sct/commit/38b646fb3082a6403422e20a501b18e66499038e))

- Merge main into search comparison branch before final verification

Signed-off-by: Marcus Baw <marcus@marcusbaw.com> ([376de0d](https://github.com/pacharanero/sct/commit/376de0d2e7959d74ee8de191c29928dab99d53f7))

- Merge pull request #216 from pacharanero/bench/search-exact-prefix-r14-r15

feat(search): add opt-in exact preferred-term ranking and compare retrieval strategies ([e35a5a7](https://github.com/pacharanero/sct/commit/e35a5a77fbc3cde05ff53e58249dc29ba99a0159))

- Merge branch 'main' into chore/homepage-docs-site ([e6059b6](https://github.com/pacharanero/sct/commit/e6059b6d638b3b16028cdc53670bc19bf7158805))

- Merge pull request #217 from pacharanero/chore/homepage-docs-site

chore: point the package homepage at the docs site ([67ca7ce](https://github.com/pacharanero/sct/commit/67ca7cea4d9d598a1895ec23b42205abf70e3e19))

- Merge main into copyable terminal examples before documentation review

Signed-off-by: Marcus Baw <marcus@marcusbaw.com> ([1eacd28](https://github.com/pacharanero/sct/commit/1eacd28b01db250fbc2714e379b0914597a9c9bb))

- Merge pull request #218 from pacharanero/docs/copyable-terminal-examples

docs: separate copyable commands from terminal output ([683b245](https://github.com/pacharanero/sct/commit/683b2459b91be7d56d9ff7f82b6947c5660f3c1c))

- Merge pull request #219 from pacharanero/feat/codelist-comments-tsv

feat(codelist): add SCTIDs with individual TSV comments in one revision ([105153c](https://github.com/pacharanero/sct/commit/105153c945cbe756f25a39849f17452f3f633577))

- Merge pull request #220 from pacharanero/fix/yaml-r122

Replace unsafe-libyaml and guard codelist sign-offs (R122) ([cd292a3](https://github.com/pacharanero/sct/commit/cd292a3ec72fc94a8685b49cb1a680c3ba4b6975))

- Merge pull request #221 from pacharanero/docs/nightly-fallback-work

docs(nightly): let the bot implement one eligible task when the queue is empty ([978eb43](https://github.com/pacharanero/sct/commit/978eb43e7219035639299fe813409576b13e174a))

- Merge pull request #222 from pacharanero/fix/chrono-r122

chore(deps): replace direct chrono use with time (R122) ([ab4c50d](https://github.com/pacharanero/sct/commit/ab4c50d91db84402cfded2d64f2ab95727201f24))

- Merge pull request #223 from pacharanero/claude/vibrant-meitner-t7n9n4

fix(serve): honour _format across FHIR routes and batch entries ([25e1808](https://github.com/pacharanero/sct/commit/25e18082928988bc6d308297cc9143cf0fdfb716))

- Merge pull request #224 from pacharanero/docs/nightly-handoff

docs(nightly): allow the assigned Claude branch and limit footer edits ([f0ae13a](https://github.com/pacharanero/sct/commit/f0ae13ac591cc351fa7029cdbd6cccb41dd44683))

- Merge pull request #228 from pacharanero/dependabot/github_actions/github-actions-minor-and-patch-312980a31b

chore(deps): bump taiki-e/install-action from 2.90.16 to 2.91.1 in the github-actions-minor-and-patch group ([34a1d7f](https://github.com/pacharanero/sct/commit/34a1d7f57e37a280df1b3e83e1a673820282f07a))

- Merge main into the Cargo dependency update after #228

Signed-off-by: Marcus Baw <marcus@marcusbaw.com> ([2ac44f5](https://github.com/pacharanero/sct/commit/2ac44f5eadf4decc28abfcbbaeaf0fc352afafd1))

- Merge pull request #225 from pacharanero/dependabot/cargo/routine-minor-and-patch-24f79def07

chore(deps): update indexmap, tokio and rmcp with cancellation-safe MCP writes ([178a5d6](https://github.com/pacharanero/sct/commit/178a5d604101bf5fec1e402e0817ab2a4b78b606))

- Merge pull request #226 from pacharanero/dependabot/cargo/rusqlite-0.44.0

chore(deps)!: upgrade rusqlite to 0.44 across the CLI, Python and Rust SDK ([288f75a](https://github.com/pacharanero/sct/commit/288f75a43f87896509bf7ad2cfede7c3669ddde6))

- Merge main into feat/scg-format after the FHIR and SQLite updates

Signed-off-by: Marcus Baw <marcus@marcusbaw.com> ([efc676a](https://github.com/pacharanero/sct/commit/efc676a3984c4230f7c42698561c19ecbbf1c025))

- Merge pull request #229 from pacharanero/feat/scg-format

feat(scg): parse and format SNOMED CT expressions offline (R28) ([8c7dd3c](https://github.com/pacharanero/sct/commit/8c7dd3cbc7065eeacccae91021eecbc7c4a2cfdb))

- Merge pull request #230 from pacharanero/claude/vibrant-meitner-bte4ja

test(cli): check one-shot SQLite readers for persistent changes (R99) ([fad9921](https://github.com/pacharanero/sct/commit/fad99212dbe8b127d6ca836dd4c0d3b424521658))

- Merge pull request #231 from pacharanero/docs/impeccable-review

docs: guide readers from installation to a local SNOMED CT search ([3e14857](https://github.com/pacharanero/sct/commit/3e1485703081ff34462df08d889064c6a0107fc7))

### Tests

- **search**: Measure the final-word prefix bound on local indexes (R14) ([f2b3cf5](https://github.com/pacharanero/sct/commit/f2b3cf56c7809a358c978fff2409b360f2d0c7a9))

- **bench**: Compare search on 200 held-out Synthea labels (R15) ([f9fc770](https://github.com/pacharanero/sct/commit/f9fc770bdf0b0e09e766736c23bef43f70e95a07))

- **sdk**: Compile the ECL limit tests without the serve feature ([e03598c](https://github.com/pacharanero/sct/commit/e03598ce11abd0e3c3167d0033e09d0a21e8ec70))

- **serve**: Avoid racing early method refusals on Windows ([d3b5729](https://github.com/pacharanero/sct/commit/d3b572975fee17cd2fc7a7e63054830d0ab95ab4))

- **cli**: Prove every one-shot reader leaves the database unchanged (R99) ([c2ced70](https://github.com/pacharanero/sct/commit/c2ced70c90acdaf0819f86635584126d41d5656e))

- **cli**: Exercise database-backed exports and hybrid retrieval (R99) ([aed7e66](https://github.com/pacharanero/sct/commit/aed7e668c03247a6621e351354e634c6070c189b))

## [0.31.0] - 2026-12-15

### Bug fixes

- **serve**: Bound work and refuse incomplete expansions ([b597d6d](https://github.com/pacharanero/sct/commit/b597d6d0cdccb9e8628e19eb51c22ce92ac12e4c))

- **serve**: Protect batch capacity and index expansions ([149ac98](https://github.com/pacharanero/sct/commit/149ac98560bb28ca20d294c10b9815f79a3d44e6))

- **serve**: Honour explicit coding versions under whole-system wildcards ([9318b80](https://github.com/pacharanero/sct/commit/9318b80615de213fe0bdee76888f75b6a5e9aee5))

- **serve**: Validate all CodeableConcept entries and retain indexed issues ([92c49d1](https://github.com/pacharanero/sct/commit/92c49d1ece057b5f10be6bc586642f9a3661c7ff))

- **serve**: Return indexed validation outcomes for unknown systems and codes ([a618e1e](https://github.com/pacharanero/sct/commit/a618e1e61c62c9158d8825468b11229180c7c86d))

- **serve**: Keep missing dependencies out of membership decisions ([047d6ef](https://github.com/pacharanero/sct/commit/047d6efe90f4410fbf1ec47cdaf9a6c1bc7f56fb))

- **serve**: Distinguish missing translations and incorrect displays ([217a5cf](https://github.com/pacharanero/sct/commit/217a5cf4a2a700592fa773d3e9d2f941764880f7))

- **serve**: Refuse incomplete unpaged expansions and expose definitions ([0f997ea](https://github.com/pacharanero/sct/commit/0f997ea011f45231f31b21053294a3d419a6e1e0))

- **serve**: Preserve deprecation markers and inactive validation issues ([c4adfca](https://github.com/pacharanero/sct/commit/c4adfca8bd2985104ee6f2ed9f98cb8c8e044851))

- **serve**: Encode expansion properties with HL7 R4 cross-version extensions ([e7d9dfe](https://github.com/pacharanero/sct/commit/e7d9dfe441a7f9eb883cf0fc8a8193d375781816))

- **serve**: Order repeated codes by numeric version before paging ([3ee83d6](https://github.com/pacharanero/sct/commit/3ee83d622f13acbe471755c291f81c7c1a3bb0ef))

- **serve**: Preserve strict language, provenance and hierarchy in expansions ([a239757](https://github.com/pacharanero/sct/commit/a2397571df24d3cb463ac65f511b7535ceb802b9))

- **serve**: Preserve withdrawn designations and diagnose supplement misuse ([1f4284f](https://github.com/pacharanero/sct/commit/1f4284f65afedada9fdb48eb13d179b3db38c9c5))

- **serve**: Advertise supported request-local expansion controls ([d0e086d](https://github.com/pacharanero/sct/commit/d0e086d46a59790fcf8152e7f2bec33ebecd6bb4))

- **serve**: Validate supplied alternate systems outside ValueSet membership ([ce5ef92](https://github.com/pacharanero/sct/commit/ce5ef92e8ddc1b91d2db349607a90f0a145a9402))

- **serve**: Keep unknown fragment membership indeterminate across validation paths ([3484bd0](https://github.com/pacharanero/sct/commit/3484bd00d319f3c6626a251ebb0a2642d7f27cf5))

- **serve**: Enforce exact SNOMED version pins on inline ValueSet operations ([145018b](https://github.com/pacharanero/sct/commit/145018b3afcfe02040b736165e341fd650b79727))

- **serve**: Identify the verified SNOMED release in pinned inline results ([0d32941](https://github.com/pacharanero/sct/commit/0d329417ed88ae98b61e3e5534130e02771411d4))

- **serve**: Identify pinned SNOMED expansions and report their scope across pages ([f75cb1a](https://github.com/pacharanero/sct/commit/f75cb1a46996c32ff41a42af96b433fceec29208))

- **serve**: Reject ambiguous inline ECL and align hierarchy and association membership ([fda01db](https://github.com/pacharanero/sct/commit/fda01db019f96679086a65b32118731097e23e09))

- **serve**: Separate inline ECL membership failures from preferred displays ([df5c0e8](https://github.com/pacharanero/sct/commit/df5c0e8c604e56d8d44a32d5d5558843005d72dd))

- **serve**: Resolve request-local R4 imports, release differences and expansion annotations ([73ec84b](https://github.com/pacharanero/sct/commit/73ec84bce976399c3b48844505f40274b544eced))

- **serve**: Recheck subsumption in each hierarchy snapshot ([8b99738](https://github.com/pacharanero/sct/commit/8b997388ce634e8a47915369a45d8aaa02931682))

### CI

- Gate protected main on RustSec and align contributor tooling (HS-1 to HS-5) ([24d52be](https://github.com/pacharanero/sct/commit/24d52be62044feb9783468f21b85e0aace4a216a))

### CI / dependencies

- **deps**: Update SQLite, CLI and CI dependencies ([ac8c729](https://github.com/pacharanero/sct/commit/ac8c729060fe8a62486b420b93b137c99967a114))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 8 updates ([#198](https://github.com/pacharanero/sct/issues/198)) ([aa90cf7](https://github.com/pacharanero/sct/commit/aa90cf7f8141567236a06dc64106feb65c616357))

- **deps**: Bump taiki-e/install-action ([#197](https://github.com/pacharanero/sct/issues/197)) ([9683668](https://github.com/pacharanero/sct/commit/9683668e652f825c9a911a5f2c5f336db9ca7cf1))

- **deps**: Bump taiki-e/install-action ([#199](https://github.com/pacharanero/sct/issues/199)) ([b1e95f3](https://github.com/pacharanero/sct/commit/b1e95f3c11402a0d003acc40c4bdce8301cf693f))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 2 updates ([#200](https://github.com/pacharanero/sct/issues/200)) ([26dd6e5](https://github.com/pacharanero/sct/commit/26dd6e5efec5228388439ca99044087cb7bf4d6c))

- **deps**: Update install-action for coverage and zizmor ([#211](https://github.com/pacharanero/sct/issues/211)) ([dae41ac](https://github.com/pacharanero/sct/commit/dae41ac972e57d56051569d391e8ec3bdf0b14c5))

- **deps**: Update Rust dependencies and supply AWS-LC for Nix ([#210](https://github.com/pacharanero/sct/issues/210)) ([5b70d49](https://github.com/pacharanero/sct/commit/5b70d49d68e142de9ab05253164a446d76e50e3e))

- **deps**: Replace yanked lockfile entries before release ([8c33e69](https://github.com/pacharanero/sct/commit/8c33e690a8fdfe1abd44acfd12251b7ae9a9b0a9))

### Chores

- Integrate the SQLite provenance regression test from main ([4686065](https://github.com/pacharanero/sct/commit/46860651beb5de6df193a34813e49253fc597257))

### Documentation

- **roadmap**: Queue bounded provenance assurance tasks ([4929663](https://github.com/pacharanero/sct/commit/49296631ccd4e2ce8ad15c9fdef34380058f8887))

- **assurance**: Correct Arrow provenance evidence inventory ([#190](https://github.com/pacharanero/sct/issues/190)) ([291f9df](https://github.com/pacharanero/sct/commit/291f9dfb5546e18d2e933436c1078bfa5d82c29a))

- Add a favicon variant of the sct mark without the pipe bars ([#201](https://github.com/pacharanero/sct/issues/201)) ([cef83b4](https://github.com/pacharanero/sct/commit/cef83b4d674d31991ac4538442385e6096e91c67))

- **roadmap**: Record demand gate for an R interface ([#202](https://github.com/pacharanero/sct/issues/202)) ([1a3578a](https://github.com/pacharanero/sct/commit/1a3578a7765743351f5a57b611c4430ff337900f))

- **roadmap**: Queue three overnight assurance tasks ([#203](https://github.com/pacharanero/sct/issues/203)) ([9e65d90](https://github.com/pacharanero/sct/commit/9e65d909decd819b687681db0e48d1a053478e5f))

- **nightly**: Suggest bounded work when the queue is empty ([#204](https://github.com/pacharanero/sct/issues/204)) ([8f0a7bc](https://github.com/pacharanero/sct/commit/8f0a7bccf5d71bdce8aa4da182a90216f5829536))

- **roadmap**: Trim completed work and schedule monthly house-style reviews ([6e04f8d](https://github.com/pacharanero/sct/commit/6e04f8d9a82556909cc9ca2b1421100e74194d92))

- **governance**: Confirm OHTF donation and propose sct after greenbook ([d2f5fe2](https://github.com/pacharanero/sct/commit/d2f5fe297a380243e9e1856d3d06aebc56e02641))

- Identify the SNOMED snapshot and licence for HL7 ecosystem 1.9.3 ([e98daa2](https://github.com/pacharanero/sct/commit/e98daa2f24cc6c7a822e87ed883c61c284bdb52f))

- **serve**: Explain clinical risks and server differences for fragment validation ([fdf1137](https://github.com/pacharanero/sct/commit/fdf113779218c74fdc542803622ef8247dee86b5))

- Record private SNOMED test authorisation and request-level blockers ([b0e9e8b](https://github.com/pacharanero/sct/commit/b0e9e8b45175552b8c62071abba52e30afe15ce3))

- **benchmarks**: Replay ten releases alongside the unreleased serve build ([d9e04c8](https://github.com/pacharanero/sct/commit/d9e04c8aefb1aa9ac17c1a4623195c938efb0e96))

- **roadmap**: Prioritise subsumption correctness and defer SQLite experiments ([5773a95](https://github.com/pacharanero/sct/commit/5773a953a122de6f481dbbc190a664e43e245f23))

### Features

- **search**: Match a partial final word in typeahead ([6f8f234](https://github.com/pacharanero/sct/commit/6f8f234d8717d37ee741a8ba5c2944c9661f71b4))

- **bench**: Replay historical FHIR releases and chart warm latency ([45a5da3](https://github.com/pacharanero/sct/commit/45a5da30fcdb9bd2bb343e9bb6b4c13870476e9d))

- **serve**: Support structured R4 codings and improve discovery (R116) ([7a940ef](https://github.com/pacharanero/sct/commit/7a940efc2965d5e3e2e2b427e3f432afa13b9ff2))

- **serve**: Validate ordered ValueSet batches and support ecosystem wire types ([f20014a](https://github.com/pacharanero/sct/commit/f20014ae1c6d92e24efbfb46090bc28c9419d5b8))

- **serve**: Expand and validate request-local terminology (R117) ([b858a83](https://github.com/pacharanero/sct/commit/b858a83f906b9021dcb9c8d48e9cf6be89ed1753))

- **serve**: Compose request-local ValueSets across systems and languages (R117) ([5926deb](https://github.com/pacharanero/sct/commit/5926deb547b2f8abafc0dc33f40e7e7e6f35ef62))

- **serve**: Validate versioned codings and expand selectable concepts (R17f) ([071eddb](https://github.com/pacharanero/sct/commit/071eddb38d8cb3b18aa879e8225b660d37266439))

- **serve**: Report terminology version failures and resolve display preferences (R17f) ([2466185](https://github.com/pacharanero/sct/commit/24661857be371cee6cd487101fec30a91451c2c1))

- **serve**: Apply explicit versionsMatch to unions and exclusions ([8b7fc9c](https://github.com/pacharanero/sct/commit/8b7fc9c8df783681d0450c1a73becb00e5f814f4))

- **serve**: Distinguish deprecated members from terminology status warnings ([0647365](https://github.com/pacharanero/sct/commit/06473656561dab6e357ebfa4ceb1a46ef309333f))

- **serve**: Apply version-bound supplements and project scalar properties ([c5b9ea5](https://github.com/pacharanero/sct/commit/c5b9ea582ea3c2e15b00e6160b699f0093abd399))

- **serve**: Search request-local expansions before paging (R17f) ([75f9753](https://github.com/pacharanero/sct/commit/75f975345e2750cdb991a11baca7c6c1060280cf))

- **serve**: Resolve case-insensitive ASCII codes without losing submitted spelling ([3a1a4f4](https://github.com/pacharanero/sct/commit/3a1a4f447f60a0648c5bec78664491f039e9dfdb))

- **serve**: Infer unambiguous systems and honour request-local validation controls ([c21a352](https://github.com/pacharanero/sct/commit/c21a3525bb3b073445ad70f0fd26f765ab8d8e7e))

- **serve**: Add bounded whole-value filters and indexed constraint errors ([72fea44](https://github.com/pacharanero/sct/commit/72fea447fbc7623080553054b0f7b7b861370d04))

- **serve**: Look up and validate supplied CodeSystems directly ([157570b](https://github.com/pacharanero/sct/commit/157570bae207191abddcb803f38cafccd9fb1a8e))

- **serve**: Scope contained ValueSet references to the owning definition ([27e0447](https://github.com/pacharanero/sct/commit/27e0447df67b70459d67fc4c213e34ca6fcdb229))

- **serve**: Translate scoped request-local ConceptMap edges in either direction ([87ab480](https://github.com/pacharanero/sct/commit/87ab48074e6768033ca9a0b02d8a3ab0f5e21ab5))

- **serve**: Validate known fragment members and flag indeterminate codes ([ce7f65c](https://github.com/pacharanero/sct/commit/ce7f65ce320047423a491c381c6a0a57e3a90869))

- **serve**: Report ambiguous codings and support explicit membership-only checks ([c24eb83](https://github.com/pacharanero/sct/commit/c24eb83da2bc1e637ede26a215a334565c8574e0))

- **serve**: Allow historical expansions with explicit inactive markers ([ba9cb1d](https://github.com/pacharanero/sct/commit/ba9cb1dc68369778cd64d8c632f0fff7205e5aad))

- **serve**: Bound maximum-size expansion requests by server page limits ([ed7f845](https://github.com/pacharanero/sct/commit/ed7f84505df778e8a7610c730ae184795f1c3d7d))

- **ecl**: Evaluate role groups, cardinalities, dotted paths and inclusive direct neighbours ([83e63e8](https://github.com/pacharanero/sct/commit/83e63e8a500be8b7941a3707cc48fc0a0dfa23ab))

- **serve**: Validate bounded post-coordinated SNOMED expressions against ECL ([b404ce3](https://github.com/pacharanero/sct/commit/b404ce3da8674a1c7bd8bdff07bfe48f0af13fcc))

### Other

- Merge main after PR #206 and remove R113 from the streamlined queue

Signed-off-by: Marcus Baw <marcus@marcusbaw.com> ([09cea9d](https://github.com/pacharanero/sct/commit/09cea9de54dc84f6bdaced348510b1edc704a002))

- Merge pull request #207 from pacharanero/perf/serve-ancestor-page

feat(serve): speed up SNOMED expansion and extend FHIR terminology support ([83c465e](https://github.com/pacharanero/sct/commit/83c465e7f943605ce13ef655ea33577271bf8716))

- Merge pull request #209 from pacharanero/feat/terminology-version-outcomes

feat(serve): extend FHIR terminology resolution and SNOMED ECL validation ([deb7b1e](https://github.com/pacharanero/sct/commit/deb7b1ec4aeb33e86e6e81d5e65a0df3cc4cff3f))

- Merge pull request #212 from pacharanero/perf/serve-subsumption-benchmarks

perf(serve): dispatch to SQLite workers and recheck live hierarchy validity ([03c22a1](https://github.com/pacharanero/sct/commit/03c22a19f6b23c84f964cbf30948f13cb75d8ecc))

- Merge pull request #213 from pacharanero/release/v0.31.0

chore(release): v0.31.0 ([83b2d5c](https://github.com/pacharanero/sct/commit/83b2d5cf5f11e71ff9d3d10acc0f0750526e431c))

### Performance

- **serve**: Validate the ancestor hierarchy once per expansion page (R115a) ([aafedfa](https://github.com/pacharanero/sct/commit/aafedfa89ff52d969c0eb5022de0a7431562d493))

- **serve**: Batch expansion reads and probe ECL membership by key (R115b-g) ([513ae91](https://github.com/pacharanero/sct/commit/513ae91c8fdb20552e3a1271d52cf6f4a1856f2e))

- **ecl**: Reuse compiled closure checks without caching their results ([fdcc171](https://github.com/pacharanero/sct/commit/fdcc1711f9a10c2978272475037dd23eb7acf7e6))

- **serve**: Reuse active descendant joins and baseline official HL7 tests ([803a5d0](https://github.com/pacharanero/sct/commit/803a5d091e0ed9dd3f01feed718e43f3bd3947af))

- **sdk**: Resolve indexed subsumption in a single read statement ([f822d9f](https://github.com/pacharanero/sct/commit/f822d9fcdc68295cdc5fe1bef7e1cb27d85d50b7))

- **serve**: Reuse verified closure structure for ECL point membership ([1d35af9](https://github.com/pacharanero/sct/commit/1d35af968d6aed9284dc19d4b126ef7944423a01))

- **serve**: Skip designation decoding for code-only validation ([58a3016](https://github.com/pacharanero/sct/commit/58a3016758eb27f3ba76dbdc3a44149b14b13f7a))

- **serve**: Dispatch database work to connection-owned threads ([ef6312f](https://github.com/pacharanero/sct/commit/ef6312ffcd3a3079de280dd7112402b6d76c12c7))

### Tests

- **provenance**: Assert complete NDJSON header round trip (R109) ([#195](https://github.com/pacharanero/sct/issues/195)) ([cb85d53](https://github.com/pacharanero/sct/commit/cb85d5337a1a2c0492fe9bbbd2830215c9d060c2))

- **provenance**: Assert full Arrow provenance round trip through IPC (R110) ([#196](https://github.com/pacharanero/sct/issues/196)) ([1e8c0f4](https://github.com/pacharanero/sct/commit/1e8c0f455b63538f5ac6c4b953183b7f2a7fb2c8))

- **paths**: Prove database selection precedence with competing artefacts (R112) ([#205](https://github.com/pacharanero/sct/issues/205)) ([b012087](https://github.com/pacharanero/sct/commit/b012087d99c2832e67c2810f58a5db79ee833fbd))

- **cli**: Prove three read commands leave a SQLite fixture unchanged (R113) ([#206](https://github.com/pacharanero/sct/issues/206)) ([b23c3f0](https://github.com/pacharanero/sct/commit/b23c3f08bf5a93c21ea5ce3c006f1f9cdad9a747))

- **serve**: Protect 388 verified HL7 general passes and document selection rules ([6ceca2d](https://github.com/pacharanero/sct/commit/6ceca2d9050ca982282504e00c4d2bf14067c4ad))

- **serve**: Gate all 412 verified HL7 general passes (R17f) ([10dc7b3](https://github.com/pacharanero/sct/commit/10dc7b313db958d8f387508a0594def96c24ef53))

- **serve**: Protect 516 verified HL7 terminology passes (R17f) ([c657788](https://github.com/pacharanero/sct/commit/c6577889b8b21e1abac6a46b2419d0867b06c20d))

- **serve**: Require all 525 verified HL7 general passes ([325e769](https://github.com/pacharanero/sct/commit/325e769550372844a9a3defb60c973e49b0a8711))

- **serve**: Protect all 571 verified HL7 general passes and document coverage ([30d4fb0](https://github.com/pacharanero/sct/commit/30d4fb0ee3275206709c74bbae6c8883d3ad9687))

- **serve**: Gate all 103 pinned SNOMED cases on authorised workstations ([1c9dc95](https://github.com/pacharanero/sct/commit/1c9dc95f93938133adfb6fe14b5087bedd943f1e))

- **python**: Verify role group counts and nested group refusal ([ea35f37](https://github.com/pacharanero/sct/commit/ea35f371faa09765fd87bf677e8d56f9506bd06b))

- **serve**: Guard warm allocations and compare PR latency on one runner ([5bd741a](https://github.com/pacharanero/sct/commit/5bd741a9a8ce43bba80ee26eaf3ec7e313f12117))

- **sqlite**: Prove SQLite restores the full NDJSON provenance header (R114) ([#208](https://github.com/pacharanero/sct/issues/208)) ([5f0e653](https://github.com/pacharanero/sct/commit/5f0e653c893705af3eaa8d415cfaec94cd77d935))

## [0.30.0] - 2026-11-22

### Bug fixes

- **ecl**: Resolve refset membership without a metadata concept ([aa1fe80](https://github.com/pacharanero/sct/commit/aa1fe800489582b46a5cbc1705f38a7fc6abd576))

- **sqlite**: Preserve valid datasets and clean failed fresh builds ([#184](https://github.com/pacharanero/sct/issues/184)) ([d2c886c](https://github.com/pacharanero/sct/commit/d2c886ca5ddb1f7a65514fefa21ab300763f3f18))

- **release**: Sign off generated release commits ([1e9c4d7](https://github.com/pacharanero/sct/commit/1e9c4d766773a4cf3575b42e2e558916852c2b53))

### CI / dependencies

- **deps**: Update dependencies and patch audited vulnerabilities ([#185](https://github.com/pacharanero/sct/issues/185)) ([9140bae](https://github.com/pacharanero/sct/commit/9140baeee9fcfe2b5633a176c9de0c6df97a1038))

- **deps**: Patch url origin stack overflow ([ecc9293](https://github.com/pacharanero/sct/commit/ecc929399e729b941df3eb131ae8e8a914e09ff6))

### Documentation

- **governance**: Begin OHTF stewardship transition ([4f9773b](https://github.com/pacharanero/sct/commit/4f9773bc6b847b8292d6f44592712502103ceb92))

- **safety**: Record initial hazards and queue bounded assurance work ([6400652](https://github.com/pacharanero/sct/commit/64006528912b3ec5e7fca5fc5c0e0d413bbf7f5a))

- **safety**: Align record with updated SAFETY.md convention ([4636beb](https://github.com/pacharanero/sct/commit/4636beb751724db3068cec98137692e227ac0440))

### Features

- **python**: Require CPython 3.11 and update CI actions ([#186](https://github.com/pacharanero/sct/issues/186)) **[breaking]** ([8279b25](https://github.com/pacharanero/sct/commit/8279b25037268dd9baa7eae9355a01b5624b70d7))

### Tests

- **serve**: Verify resource mutation refusal and preserve sidecar evidence ([#187](https://github.com/pacharanero/sct/issues/187)) ([626c213](https://github.com/pacharanero/sct/commit/626c213b13b7bd651d1c9aa616005d620398be3a))

- **fst**: Verify full provenance carriage in both label modes ([#188](https://github.com/pacharanero/sct/issues/188)) ([9041aa1](https://github.com/pacharanero/sct/commit/9041aa19d79cff711cd32098eb55ba63bd80e9f3))

## [0.29.1] - 2026-11-10

### Bug fixes

- **benchmarks**: Describe FHIR comparison boundaries ([f80559d](https://github.com/pacharanero/sct/commit/f80559d41da856aa9c08b8c613f8d28bb06bcd18))

- **rf2**: Classify OPCS-4 v4.10/v4.11 maps as opcs4 ([b00dbd1](https://github.com/pacharanero/sct/commit/b00dbd11ba58727cbd006c706bb047d2f205184c))

- **ecl**: Stop self-including ECL constraints returning ids absent from the database ([b7e2604](https://github.com/pacharanero/sct/commit/b7e2604b8f3463c450c4e762a1750182a05874c0))

- **ecl**: Explicit HISTORY (refset) honours a refset absent from concepts (R102a) ([#173](https://github.com/pacharanero/sct/issues/173)) ([790e1d8](https://github.com/pacharanero/sct/commit/790e1d8509a61b0a89f1664b07e6de334d1bbeb8))

### CI

- Update PyPI publishing action for security fix ([ce10105](https://github.com/pacharanero/sct/commit/ce1010524a8876f264ee5f21b4f76505ba4f5ac0))

### CI / dependencies

- **deps**: Bump the github-actions-minor-and-patch group with 3 updates ([#167](https://github.com/pacharanero/sct/issues/167)) ([9d48764](https://github.com/pacharanero/sct/commit/9d48764d2438143df72ed40def64982bef10a84d))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 3 updates ([#166](https://github.com/pacharanero/sct/issues/166)) ([fb4097c](https://github.com/pacharanero/sct/commit/fb4097caa8e52c127633bdfebbba15f5c4eb97a9))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 5 updates ([#168](https://github.com/pacharanero/sct/issues/168)) ([7111c04](https://github.com/pacharanero/sct/commit/7111c04e66d3dc957e539e159892f4ad48c1f9ba))

- **deps**: Bump pyo3 from 0.29.3 to 0.30.1 in /python ([#171](https://github.com/pacharanero/sct/issues/171)) ([fe6da79](https://github.com/pacharanero/sct/commit/fe6da79b5abd53cd56b8ea9f6d098276123105c4))

- **deps**: Bump zip from 8.6.0 to 9.0.2 ([#169](https://github.com/pacharanero/sct/issues/169)) ([a8df9c9](https://github.com/pacharanero/sct/commit/a8df9c9f9c5521df614c1e965265f0ffd58000e3))

- **deps**: Bump taiki-e/install-action ([#170](https://github.com/pacharanero/sct/issues/170)) ([24669eb](https://github.com/pacharanero/sct/commit/24669eb1ce15365bda3d437b0d744b1e7e258f4e))

- **deps**: Bump zip from 9.0.2 to 9.0.5 ([#174](https://github.com/pacharanero/sct/issues/174)) ([8e7ec80](https://github.com/pacharanero/sct/commit/8e7ec80f9b7ca9c6707f8d7196daa2dce3d278db))

- **deps**: Bump the github-actions-minor-and-patch group with 4 updates ([#178](https://github.com/pacharanero/sct/issues/178)) ([8a45b03](https://github.com/pacharanero/sct/commit/8a45b03d9a06018d716cd9cd43f3e1277f1fe78c))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 4 updates ([#175](https://github.com/pacharanero/sct/issues/175)) ([08d49ee](https://github.com/pacharanero/sct/commit/08d49ee0b4104ab8a18550332a07d0936d838e57))

- **deps**: Bump taiki-e/install-action ([#179](https://github.com/pacharanero/sct/issues/179)) ([dfa449e](https://github.com/pacharanero/sct/commit/dfa449ecb320aa0bbbf4d1254174ebed829aa471))

- **deps**: Bump rusqlite from 0.40.2 to 0.41.1 ([#181](https://github.com/pacharanero/sct/issues/181)) ([9ac00c0](https://github.com/pacharanero/sct/commit/9ac00c0739a591675b7672630c0d53355e83c467))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 4 updates ([#180](https://github.com/pacharanero/sct/issues/180)) ([09ac4b6](https://github.com/pacharanero/sct/commit/09ac4b6e1423c77c92be17a539b6ab5e55f41970))

- **deps**: Bump jetdb from 0.3.3 to 0.4.0 ([#182](https://github.com/pacharanero/sct/issues/182)) ([c06dc98](https://github.com/pacharanero/sct/commit/c06dc98cf8e15f0af48383106e6a3a1d4ff5ec59))

### Documentation

- **benchmarks**: Refresh v0.29.0 evidence ([c8540d8](https://github.com/pacharanero/sct/commit/c8540d83401284010f5f766987ba9fcd8993e1a7))

- **agents**: Commit validated work by default ([1531c4d](https://github.com/pacharanero/sct/commit/1531c4d3d6a9339add254739a3bf80e6dba5176d))

- Relocate marimo workbench specification ([350b299](https://github.com/pacharanero/sct/commit/350b29944be3268e23d3ab1483ebff7e42d285de))

- **roadmap**: Record self-including ECL returning absent identifiers (R102) ([1bb0930](https://github.com/pacharanero/sct/commit/1bb0930d76aea605c8aeb9bd7122e236af71dee2))

- **roadmap**: Record R62 retrieval comparison evidence (R14, R15) ([d1ea53c](https://github.com/pacharanero/sct/commit/d1ea53cc28b0a1c117f065ac1d35119df8a0640d))

- **roadmap**: Record v2-moe R62 comparison ([1084c94](https://github.com/pacharanero/sct/commit/1084c940909fb5945077e4a1c46d28b81701e955))

- **roadmap**: Add R103 concept_maps count drop and R104 Parq/OCI private distribution POC ([6d5278e](https://github.com/pacharanero/sct/commit/6d5278e98cf1c80047ff5af055cc473bd4fbe9b2))

- **roadmap**: Resolve R103 - concept_maps drop was a Read v2 import, not a release change ([83a026f](https://github.com/pacharanero/sct/commit/83a026f1721550700d699b4c9da2687e2640c340))

- **roadmap**: Record unloaded maps found in the 43.0.1 audit under R32 ([f7e1d35](https://github.com/pacharanero/sct/commit/f7e1d35ccce4bbb67ad4cd68b1d89351a0dd349e))

- **roadmap**: Record why the SNOMED-to-SNOMED pathology map is not loaded into crossmaps ([e375030](https://github.com/pacharanero/sct/commit/e3750304793f722790599298618613ed8b99e9a7))

- **roadmap**: Record R104 step 1 Parquet determinism audit ([ab6dd84](https://github.com/pacharanero/sct/commit/ab6dd847aa9061f727d65186a81767fcd3a0f39b))

- Define nightly triage and queue ECL audit ([5cf8342](https://github.com/pacharanero/sct/commit/5cf8342a3d695c123ec231fed155fc20fcab9b72))

- **roadmap**: Record R102 refset-operand audit and queue R102a ([#172](https://github.com/pacharanero/sct/issues/172)) ([2e70b3e](https://github.com/pacharanero/sct/commit/2e70b3eab2a2d816be3baf4c8a1cb631842de7d2))

### Features

- **bench**: Compare retrieval strategies ([9d11685](https://github.com/pacharanero/sct/commit/9d1168580a2a968f5aa161ff61eeafdd322724d4))

- **search**: Add experimental weighted hybrid retrieval ([efabfc4](https://github.com/pacharanero/sct/commit/efabfc4fe8094f1b5e685a3fd0ed0ea55fb68faa))

- **info**: List available crossmaps and code lookups for a database ([a48698c](https://github.com/pacharanero/sct/commit/a48698caebf70f5bb74554f6b2dceaeffe42828f))

- **rf2**: Load the ICD-O simple map into crossmaps as icdo ([30bb096](https://github.com/pacharanero/sct/commit/30bb09660d45f556f11373577c8964c5a3ce3216))

- **map**: Accept icdo as a terminology in sct map, the SDK, MCP and Python stubs ([26b9fdb](https://github.com/pacharanero/sct/commit/26b9fdb2e06b991fe38b2d16e1947887ff0458b5))

### Tests

- **ecl**: Add association refset concepts to the synthetic fixture ([67d06af](https://github.com/pacharanero/sct/commit/67d06af438e1592e761e6b4f71e72d551de7f568))

## [0.29.0] - 2026-10-15

### CI

- **fhir**: Add independent validator gate ([06539f1](https://github.com/pacharanero/sct/commit/06539f15908ee478a28ada047f9a6f4f4bec3f19))

### Documentation

- **fhir**: Document typed operation support ([2841a67](https://github.com/pacharanero/sct/commit/2841a673305b8c0472859f93fa08771e25ba5210))

### Features

- **fhir**: Support typed operation inputs ([da2f7d7](https://github.com/pacharanero/sct/commit/da2f7d7893a07e4f132d1343720c77117598b9d2))

- **cite**: Add provenance citations ([74a3e69](https://github.com/pacharanero/sct/commit/74a3e69437c85b8bf4bf311807859538529db7e0))

### Other

- Merge branch 'main' into claude/practical-gates-gykn42 ([da42084](https://github.com/pacharanero/sct/commit/da42084ce08ad281ed026cebdc2fb8a0a4f2d634))

- Merge pull request #165 from pacharanero/claude/practical-gates-gykn42

test(ingest): clear RF2/NDJSON ingestion panic-risk audit lead ([9e651b4](https://github.com/pacharanero/sct/commit/9e651b4c881405423b85aec889637a672a05210e))

### Performance

- **fhir**: Cache lookup metadata and statements ([7bf8242](https://github.com/pacharanero/sct/commit/7bf82425f0fe22b47ef23367c7651bfdb6266766))

### Tests

- **ingest**: Audit RF2/NDJSON build paths for panics on malformed input ([f58c045](https://github.com/pacharanero/sct/commit/f58c04542a8ab714463dd3026b1d93b21bed9c23))

- **ingest**: Satisfy clippy sliced_string_as_bytes ([d660088](https://github.com/pacharanero/sct/commit/d6600884a4c0a3a7687208ca7582a96966fe791f))

- **ingest**: Enforce malformed input contracts ([468f3dd](https://github.com/pacharanero/sct/commit/468f3dd324ad0b80e19e6db7f5148c7c1f367de5))

## [0.28.0] - 2026-10-14

### Bug fixes

- **ecl**: Reject grouped attribute refinements instead of flattening them ([#150](https://github.com/pacharanero/sct/issues/150)) ([9673e51](https://github.com/pacharanero/sct/commit/9673e516e674f77120faffa6ffd6b501b99cf518))

- **history**: Gate explicit history operations on the history companion marker (R93) ([#153](https://github.com/pacharanero/sct/issues/153)) ([2225e57](https://github.com/pacharanero/sct/commit/2225e5747baca7733f374b9e4c114a6938d156fd))

- **map**: Gate ICD-10/OPCS-4 crossmap lookups on loaded evidence (R95) ([#154](https://github.com/pacharanero/sct/issues/154)) ([9a923fe](https://github.com/pacharanero/sct/commit/9a923fe6a568e259c9527e38d603358f0b8ad445))

- **provenance**: Preserve companions through Arrow metadata round trip ([1def1e2](https://github.com/pacharanero/sct/commit/1def1e20fff9412a3f5987672366d44e7db6015c))

### CI / dependencies

- **deps**: Bump rmcp ([#151](https://github.com/pacharanero/sct/issues/151)) ([698de3d](https://github.com/pacharanero/sct/commit/698de3dbd22ba585a256e70e2d6383b3868ebb07))

- **deps**: Bump the github-actions-minor-and-patch group with 3 updates ([#152](https://github.com/pacharanero/sct/issues/152)) ([8b54787](https://github.com/pacharanero/sct/commit/8b547874b2cae2a26bf1370e25b6a5b5f6877e1e))

- **deps**: Bump arrow from 59.3.0 to 60.0.0 ([#156](https://github.com/pacharanero/sct/issues/156)) ([62c2322](https://github.com/pacharanero/sct/commit/62c23224e45d82a038bf27d2fed214205c5bfebc))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 2 updates ([#155](https://github.com/pacharanero/sct/issues/155)) ([1d30a7e](https://github.com/pacharanero/sct/commit/1d30a7ed477878e130f7c11f8d68a32447133963))

- **deps**: Bump taiki-e/install-action ([#158](https://github.com/pacharanero/sct/issues/158)) ([402b4f5](https://github.com/pacharanero/sct/commit/402b4f51fb4a9c4e1531d6d52a5ee267f7065635))

- **deps**: Bump taiki-e/install-action ([#161](https://github.com/pacharanero/sct/issues/161)) ([b905e0b](https://github.com/pacharanero/sct/commit/b905e0bbc64fa78ed2dc6fbca10d7a637c7cb190))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 5 updates ([#162](https://github.com/pacharanero/sct/issues/162)) ([50b63b1](https://github.com/pacharanero/sct/commit/50b63b156b296fe3d1fd3c67ad5a53a5319107a5))

- **deps**: Bump rustls from 0.23.38 to 0.23.45 ([28b4b5c](https://github.com/pacharanero/sct/commit/28b4b5ce475cadf44fff8f508eeab75fd0e8deb7))

### Documentation

- **lens**: Record that the ECL editor licensing question is settled ([39f3341](https://github.com/pacharanero/sct/commit/39f3341af4c3a1d2730a9af620735cd3cdad7374))

- **roadmap**: Restructure page order, roadmap R94/R95, tidy R15 ([12d4ac1](https://github.com/pacharanero/sct/commit/12d4ac11699ddfd3e7722637367c30196c826a74))

- **spec**: Add the decision-flag submission builder to job 4 ([92f79e1](https://github.com/pacharanero/sct/commit/92f79e124e9f326595776be8c74693408c46b574))

- **spec**: Propose sct cite and ods-inspired assurance work (R96-R100) ([3d3ee76](https://github.com/pacharanero/sct/commit/3d3ee7651640931337677ae065c238ddd34b2f60))

- **roadmap**: Replenish the autonomous queue (R97, one new unchecked lead) ([77437c6](https://github.com/pacharanero/sct/commit/77437c62484faab00dbf8b82e14923548a971396))

- **roadmap**: Queue R16a and R99-inventory per Marcus's answers ([f770f43](https://github.com/pacharanero/sct/commit/f770f4377ddc6f702bb83d65bf1fc3b67ef52a59))

- **spec**: Inventory named guarantees against their tests (R99-inventory) ([ed36f5b](https://github.com/pacharanero/sct/commit/ed36f5b5b2653c6dce15b34750da3c4e1f1ab0c2))

- **spec**: Correct named guarantee inventory ([d368e74](https://github.com/pacharanero/sct/commit/d368e74de1afe2b5b59e00bf9dc132231d47edb5))

### Features

- **search**: Add `sct search lexical|semantic|fuzzy` as one front door (R14) ([0f90bd4](https://github.com/pacharanero/sct/commit/0f90bd4ae5b0f0329c3920ea563c948d877a4a89))

- **serve**: Support $expand's R5 property parameter (R16a) ([#159](https://github.com/pacharanero/sct/issues/159)) ([046aac3](https://github.com/pacharanero/sct/commit/046aac385bfda406483e178c980519f4db96acab))

### Other

- Merge branch 'main' into claude/practical-gates-vgqbye ([795645b](https://github.com/pacharanero/sct/commit/795645b0fef8377a62cb5eccfb5b65dbd9c632c9))

- Merge pull request #163 from pacharanero/dependabot/cargo/rustls-0.23.45

chore(deps): bump rustls from 0.23.38 to 0.23.45 ([0201ddc](https://github.com/pacharanero/sct/commit/0201ddc93d7062d711954eda582c2d8c53d0d875))

- Merge remote-tracking branch 'origin/main' into claude/practical-gates-vgqbye ([4adb6f3](https://github.com/pacharanero/sct/commit/4adb6f3f35c7cd9a82ba9b30a51881b694696fa1))

- Merge pull request #160 from pacharanero/claude/practical-gates-vgqbye

docs(spec): inventory named guarantees against their tests (R99-inventory) ([2c764ec](https://github.com/pacharanero/sct/commit/2c764ec8fafe76b68f56e15d0acbe22a0ac96d0b))

- Merge pull request #164 from pacharanero/claude/practical-gates-fltgp6

fix(provenance): preserve companions through Arrow metadata round trip (R97) ([df22f46](https://github.com/pacharanero/sct/commit/df22f467ce6b514383916ba7fb72a3b5e8389f6e))

### Performance

- **serve**: Cache TCT capability for subsumption ([fbdb04f](https://github.com/pacharanero/sct/commit/fbdb04f7aef5afc9365870ecf78b0478e06afe8c))

### Tests

- **provenance**: Verify Arrow companion round trip ([a6948e5](https://github.com/pacharanero/sct/commit/a6948e5d0b962d06dc32b62a747057fc0f1067a2))

## [0.27.0] - 2026-09-26

### Documentation

- **spec**: Define the marimo SNOMED workbench ([6384c9a](https://github.com/pacharanero/sct/commit/6384c9a2c0c39f73a66e133b2641d56f9ea92be3))

- **spec**: Queue R92 and R93 for nightly agents ([31ffabd](https://github.com/pacharanero/sct/commit/31ffabd4afc8ee54f676ff968a467d9253f1ee59))

- **conformance**: Record FHIR and ECL evidence ([1318f72](https://github.com/pacharanero/sct/commit/1318f724fb1b811c57e4f599f1e61eb60edcdc4c))

### Features

- **serve**: Add sct serve --cors-origin (R91) ([#149](https://github.com/pacharanero/sct/issues/149)) ([d4d7a1e](https://github.com/pacharanero/sct/commit/d4d7a1ea0b3f71ff50bae34cf4fa03c5f7efd0dd))

- **serve**: Harden FHIR resource identities ([0699520](https://github.com/pacharanero/sct/commit/0699520a9741b0d3d74e62de02784097a7ea1615))

## [0.26.1] - 2026-09-23

### Bug fixes

- **mcp**: Avoid deprecated rmcp config aliases ([26367bf](https://github.com/pacharanero/sct/commit/26367bf5f8d2d771b8bc0aa06cd3daecdb556618))

## [0.26.0] - 2026-09-22

### Bug fixes

- **diff**: Say which artefact type --old/--new expect, reject wrong type clearly ([5ed06cd](https://github.com/pacharanero/sct/commit/5ed06cdece447305a84077ca5f28173b08a1a763))

- **config**: Reject unrecognised config.toml keys instead of silently defaulting ([72a9bf4](https://github.com/pacharanero/sct/commit/72a9bf4a585d19fa84f42ee0b8d4ccc6952a992c))

- **config**: Say what a rejected config.toml costs, and say it once ([ce51db9](https://github.com/pacharanero/sct/commit/ce51db981feafcca5b81ee351c5731288971b539))

- **ecl**: Warn when a |term| annotation does not match its concept ([b47d8ea](https://github.com/pacharanero/sct/commit/b47d8eafd629c9bf97becdfe3903194891a0fb12))

- **ecl**: Reject orphaned term annotations ([0d8622a](https://github.com/pacharanero/sct/commit/0d8622a8d6a656d7a9f7256fd098aab5188a1734))

- **codelist**: Reject data that changes persisted membership ([fbad158](https://github.com/pacharanero/sct/commit/fbad158fa2b787f2d2c548c2bfc8aa97c0a3bf0f))

- **output**: Keep display data out of record and markup syntax ([b848536](https://github.com/pacharanero/sct/commit/b848536b946959ee7a7103369ac25da665ff764c))

- **render**: Isolate identifiers from executable and document syntax ([45d0acd](https://github.com/pacharanero/sct/commit/45d0acd57fdd0cf2fac3d9830f206ed0d4b12026))

- **ecl**: Separate identifiers and annotations from query syntax ([f65bccc](https://github.com/pacharanero/sct/commit/f65bcccf9a201297fcd41aa00b3a37b1a6c4e737))

- **rf2**: Resolve layered component identities before projection ([eb4683f](https://github.com/pacharanero/sct/commit/eb4683ff89a148e375712666267b9edecea8ec88))

- **ecl**: Bind history supplements to their subexpressions ([58bfea3](https://github.com/pacharanero/sct/commit/58bfea3aae026e8b3e1388a15c7ea9354a78bccd))

- **fhir**: Preserve empty codelist semantics in ValueSet definitions ([6dcb6a8](https://github.com/pacharanero/sct/commit/6dcb6a84a26ab731f7c58988057fd105615e135c))

- **fhir**: Enforce expansion input guards across routes ([0a39564](https://github.com/pacharanero/sct/commit/0a3956423ea5398b2bf7daf0baad48c2b2eb6956))

- **mapping**: Preserve distinct correlation claims ([709a338](https://github.com/pacharanero/sct/commit/709a33840738abdf4e329f9e7c76f011888ddbcc))

- **rf2**: Preserve literal quotation marks in TSV fields ([65d371c](https://github.com/pacharanero/sct/commit/65d371c86dc7bf7b82a6a2b3755356c878787cfe))

- **markdown**: Refuse nonempty export destinations ([a90a7fc](https://github.com/pacharanero/sct/commit/a90a7fc5e6c62f96beb87016e3ab2e11744f01dd))

- **serve**: Treat an empty version part as stating no version ([#144](https://github.com/pacharanero/sct/issues/144)) ([5888ba8](https://github.com/pacharanero/sct/commit/5888ba839e51699d4ac19f7be7fcb4e64793306e))

### CI

- Replace dtolnay/rust-toolchain with plain rustup ([b5c9e7a](https://github.com/pacharanero/sct/commit/b5c9e7ac8b7d1533e6ae0dbbbb12f20845c5cb44))

- Install the file-selected Rust toolchain consistently ([184fe30](https://github.com/pacharanero/sct/commit/184fe305c07e3e69f62ef20050236ee47328e97f))

### CI / dependencies

- **deps**: Update indexmap, toml, and open ([#129](https://github.com/pacharanero/sct/issues/129)) ([3b7c873](https://github.com/pacharanero/sct/commit/3b7c87362a12a577a0ac83e6bea55a104a23686d))

- **deps**: Update taiki-e/install-action to v2.87.2 ([#130](https://github.com/pacharanero/sct/issues/130)) ([6d74bd6](https://github.com/pacharanero/sct/commit/6d74bd6359fad068d928c7144bc1b176aba1abfd))

- **deps**: Update taiki-e/install-action to v2.87.8 ([#141](https://github.com/pacharanero/sct/issues/141)) ([de0303a](https://github.com/pacharanero/sct/commit/de0303a8d56cf89e8203e9c56d6957096e62f9cb))

- **deps**: Update arrow, parquet, rmcp, ureq, toml, indexmap, and open ([#142](https://github.com/pacharanero/sct/issues/142)) ([dfc80a9](https://github.com/pacharanero/sct/commit/dfc80a93ac58b03a96c887253c1637a7b2430abf))

- **deps**: Bump DeterminateSystems/nix-installer-action from 22 to 23 ([#147](https://github.com/pacharanero/sct/issues/147)) ([45d6549](https://github.com/pacharanero/sct/commit/45d6549c75ab3c0191e037ec2673a4675496db68))

- **deps**: Bump taiki-e/install-action ([#146](https://github.com/pacharanero/sct/issues/146)) ([1a5b06e](https://github.com/pacharanero/sct/commit/1a5b06eb743ab5a60c882d4e19313d56127f5861))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 5 updates ([#145](https://github.com/pacharanero/sct/issues/145)) ([854c9f8](https://github.com/pacharanero/sct/commit/854c9f8968cf3c1943bdfc73b08e1a6cfae68a0d))

### Documentation

- **spec**: Queue R69 - warn on mismatched ECL term annotations ([8e04d67](https://github.com/pacharanero/sct/commit/8e04d6755432ccf966a7c9acc9a8b43dba3e2b7a))

- **spec**: Add point-in-time evidence to R25 from a real longitudinal workload ([d891bfe](https://github.com/pacharanero/sct/commit/d891bfea55a66cafee9509206d5605b97b047f6e))

- **sdk**: Use the feature-independent association helper in doctests ([d89180d](https://github.com/pacharanero/sct/commit/d89180d2e9d36c805109dc45de467cc49ea75fda))

- Require class-wide bug fixes and output-boundary assurance ([1344a24](https://github.com/pacharanero/sct/commit/1344a245a472fff495c4c5fe139dcaaad0a268ba))

- **agents**: Link class-wide fix guidance ([97a29b8](https://github.com/pacharanero/sct/commit/97a29b8dbf022a8904acd1df91e984bc5f3faaaf))

- **agents**: Verify remote state before recovering commits ([7825924](https://github.com/pacharanero/sct/commit/78259240a6e019f5a0f8b34db8161440feb54b89))

- **spec**: Specify refset discovery and evidence stages R84-R88 ([afaa3ac](https://github.com/pacharanero/sct/commit/afaa3ac4e457e3cd23ff72918f6c47d5a51cd7fb))

- **spec**: Queue R89 empty version pins and R90 fhir_vs=refset ([7aed4d5](https://github.com/pacharanero/sct/commit/7aed4d5cb84eb0b3af4cf552a99818f92e70b498))

- **spec**: Build the R38 atlas from reusable interface elements ([9d9b15f](https://github.com/pacharanero/sct/commit/9d9b15fa7f8a13e1d43e1079e6ae34698ef7a855))

- **spec**: Queue R91 sct serve --cors-origin ([64cddae](https://github.com/pacharanero/sct/commit/64cddaea10532c21135de8f8573f3bce533dc1c4))

- **spec**: Correct the R25 edition cliff to the 2025 release ([be84e6a](https://github.com/pacharanero/sct/commit/be84e6ab7dd5587fd579233b142cad9e976da7f8))

### Features

- **serve**: Implement the ?fhir_vs=refset implicit value set (R90) ([#148](https://github.com/pacharanero/sct/issues/148)) ([916780d](https://github.com/pacharanero/sct/commit/916780d04f1a6a11cecab8ec4dccefa8a2faab41))

### Other

- Merge pull request #127 from pacharanero/fix/diff-artefact-docs

fix(diff): say which artefact type --old/--new expect, reject wrong type clearly ([7243849](https://github.com/pacharanero/sct/commit/72438498ddad1f04af2e62c8875eb09cfed0cfb5))

- Merge pull request #126 from pacharanero/claude/practical-gates-vfh1v7

fix(config): reject unrecognised config.toml keys instead of silently defaulting ([e95f7d9](https://github.com/pacharanero/sct/commit/e95f7d91e7e4ce83ef82b17468565d0b933be93f))

- Merge pull request #128 from pacharanero/claude/practical-gates-v1u3p5

fix(ecl): warn when a |term| annotation does not match its concept ([0113c57](https://github.com/pacharanero/sct/commit/0113c57b3aeb33338175c385054873aa33851807))

## [0.25.0] - 2026-09-03

### Bug fixes

- **trud**: Fsync downloaded file before persisting in sct trud download ([5dce63d](https://github.com/pacharanero/sct/commit/5dce63dcacd4efb371e9c44c3d6a5a812a1cc6de))

- **lexical**: Fail loud when the FTS index is empty (R67) ([149024a](https://github.com/pacharanero/sct/commit/149024a19941d7be7974896c9bab62254c12d0bf))

- **lexical**: Print the empty-index diagnostic once per batch ([1471a44](https://github.com/pacharanero/sct/commit/1471a444bf87bb6d2ec2fea6908608632a6f6480))

- **tests**: Make two tests platform-neutral after first Windows CI run ([3b1ff4b](https://github.com/pacharanero/sct/commit/3b1ff4bec6ef20f5e12e9fd37d578700a90f8221))

### Build

- **deps**: Bump open ([fd05841](https://github.com/pacharanero/sct/commit/fd0584155746a9c3b9e94bffd9bed08dccd0c198))

- **deps**: Bump taiki-e/install-action ([bdd5019](https://github.com/pacharanero/sct/commit/bdd5019914bfa1d73d115e939d07a4b5c2f5c17d))

### CI

- Pin actions/deploy-pages to v5.0.1 and use exact semver pin comments ([574dc8c](https://github.com/pacharanero/sct/commit/574dc8c051ee42e62cacdc9e91f987b209518d92))

- Run the test suite on Windows in a parallel windows-test job ([9e14005](https://github.com/pacharanero/sct/commit/9e14005800477d691e89098ac08ff01a7ccc9b2d))

### Documentation

- **spec**: Clear bug-audit leads #2 (forwarding loops) and #4 (FST staleness) ([850e3ea](https://github.com/pacharanero/sct/commit/850e3eaa92f2d3e07ab98f3f8987079d530f922b))

- **spec**: Clear bug-audit lead #1 (ECL parser robustness at serve boundary) ([9ef3943](https://github.com/pacharanero/sct/commit/9ef39430cf8c1f2a696a3d2245fd869e5711d82d))

- **spec**: Record 2026-08-29 roadmap unblocking decisions ([9d052d0](https://github.com/pacharanero/sct/commit/9d052d05d20b8890c5b02c7ecf1cc8c34a4e58ff))

- **spec**: Refine LOINC architecture direction - same-DB now, SNOMED-optional long term ([c5adbf2](https://github.com/pacharanero/sct/commit/c5adbf260eb8082c77dc5ca5849ec93d37dd1557))

- **spec**: Clear completed work and resolved bug-audit leads ([1147459](https://github.com/pacharanero/sct/commit/1147459dbecb9f3b1dc9892ba94e6a67c46a7c93))

- Prep LOINC 2.83 staging, hat-tip Regenstrief, roadmap R64 download tooling ([f8980c3](https://github.com/pacharanero/sct/commit/f8980c3a9d3fc4317612f13b51defff2ad7e2f73))

- **spec**: Record LOINC shipping decision in R61 ([64ae13c](https://github.com/pacharanero/sct/commit/64ae13c3b3b377a426edf8237e425c8ffd8bf01b))

- **spec**: Draft LOINC ingest design (spec/loinc.md), link from R61 ([0ce6108](https://github.com/pacharanero/sct/commit/0ce61084f434e7c6c5a5dfd81a0cea80b519d8e3))

- **spec**: LOINC freshness automation (R65) + R64 API contract known ([1f8aec6](https://github.com/pacharanero/sct/commit/1f8aec6fb538ad7a9bd886160579d81b6b8ccecf))

- **spec**: Mark R62 complete after maintainer clinical review ([a80d261](https://github.com/pacharanero/sct/commit/a80d2613d81653ff26225314a9f279b81ebf948d))

- **spec**: Inventory SNOMED-required couplings (R63-inventory) ([626ca1d](https://github.com/pacharanero/sct/commit/626ca1d70b185eb5f1ab280b9874b13a24cf3377))

- **spec**: Mark R63-inventory complete after merging the inventory ([ca3c9bf](https://github.com/pacharanero/sct/commit/ca3c9bf4cec8be0dfc4fc455bba1353c8a083018))

- **spec**: Queue R67 - fail loud on empty FTS index (from OHH user report) ([d8805d6](https://github.com/pacharanero/sct/commit/d8805d6a23989d741002a6a05740beb6c4929185))

- **spec**: Clear Python bindings error-mapping bug-audit lead ([d9b072c](https://github.com/pacharanero/sct/commit/d9b072c9baa5a24d6fa5686c932c2ba62a600c6b))

- **spec**: Queue R68 - ECL history supplements, with evidence from a real longitudinal workload ([e6ffee5](https://github.com/pacharanero/sct/commit/e6ffee516f9a1bb5630043b138b210b86eec8049))

- **roadmap**: Delete completed work instead of ticking it, split R61 ([7eb408e](https://github.com/pacharanero/sct/commit/7eb408e5e008610b0b0e9a3a642b106c8f979359))

### Features

- **bench**: Add R62 guideline-derived semantic-search corpus (67 cases) ([d82aee0](https://github.com/pacharanero/sct/commit/d82aee03e6e40fd15a9cf4a9ff7de4d0e4fc4906))

- **ecl**: Implement history supplements ({{ + HISTORY }}) (R68) ([38e8604](https://github.com/pacharanero/sct/commit/38e8604ca6b97c345adf7daa3c87a964a4b274ec))

### Other

- Merge pull request #117 from pacharanero/claude/practical-gates-9kg541

Clear bug-audit lead #1: ECL parser robustness at the serve boundary ([963a2f9](https://github.com/pacharanero/sct/commit/963a2f954db08db293aa9de8f361c19888508b6d))

- Merge pull request #118 from pacharanero/claude/practical-gates-tiok5l

docs(spec): inventory SNOMED-required couplings (R63-inventory) ([266df63](https://github.com/pacharanero/sct/commit/266df638e84153ac7c6aa4a3db0db8d2887a408d))

- Merge pull request #119 from pacharanero/claude/practical-gates-0s4c2g

fix(trud): fsync downloaded file before persisting in sct trud download ([d19873d](https://github.com/pacharanero/sct/commit/d19873d8585331155d803915cd8211c5dba2de5d))

- Merge pull request #120 from pacharanero/dependabot/cargo/routine-minor-and-patch-03c5edf47b

build(deps): bump open from 5.4.1 to 5.4.2 in the routine-minor-and-patch group across 1 directory ([9f697ea](https://github.com/pacharanero/sct/commit/9f697ead5f84be8671b4f58ad154908a57a53817))

- Merge pull request #121 from pacharanero/dependabot/github_actions/github-actions-minor-and-patch-f19db42209

build(deps): bump taiki-e/install-action from 2.86.2 to 2.86.7 in the github-actions-minor-and-patch group ([899e78e](https://github.com/pacharanero/sct/commit/899e78edcebf58d436fa5abce93760a46738ea5a))

- Merge pull request #122 from pacharanero/claude/practical-gates-ohcuvi

docs(spec): clear Python bindings error-mapping bug-audit lead ([e780154](https://github.com/pacharanero/sct/commit/e7801549919d7b8afa1bc1702c8254a900d754f5))

- Merge pull request #123 from pacharanero/claude/practical-gates-m9n58s

fix(lexical): fail loud when the FTS index is empty (R67) ([3499401](https://github.com/pacharanero/sct/commit/3499401da8a50a36d9033d1f49ded10ff5579c01))

- Clear Windows path-handling audit lead for CodelistRoot

Verify against the pinned toolchain's actual std source (1.95.0) that
resolve_new_file/candidate/ensure_no_symlinks already handle Windows
correctly: Path::components() treats '/' and '\' as equivalent
separators, so backslash '..' traversal is caught the same way as on
Unix; drive-relative ("C:foo") and root-relative ("\foo") paths are
not Path::is_absolute() on Windows, so their leading Prefix/RootDir
component hits the existing bail; and junctions carry the same
reparse "name surrogate" bit as real symlinks, so
FileType::is_symlink() (used via ensure_no_symlinks) already blocks
them, since symlink_metadata opens with FILE_FLAG_OPEN_REPARSE_POINT
and never follows the reparse point.

Add cfg(windows) regression tests for the traversal/drive-relative
cases, and record the cleared verdict in the roadmap's bug-audit
log so the lead isn't re-checked. Separately noted there (not fixed,
a CI-cost decision): ci.yml's windows-check job runs `cargo check`
only, so these tests - and the pre-existing Unix-gated ones - do not
execute on any CI runner today.

Co-Authored-By: Claude Sonnet 5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01TfP4h7DLzCJAzc6YrHR62U ([1d04375](https://github.com/pacharanero/sct/commit/1d0437535fd1f20fdc3d37617c26fb2f5152103c))

- Merge pull request #124 from pacharanero/claude/practical-gates-1q208h

Clear Windows path-handling audit lead for CodelistRoot ([98aae5e](https://github.com/pacharanero/sct/commit/98aae5ea19a12994efbbd088e210adffb8da38ef))

- Merge pull request #125 from pacharanero/ci/windows-test-job

ci: run the test suite on Windows in a parallel windows-test job ([f00f9f3](https://github.com/pacharanero/sct/commit/f00f9f3dcb6a6800002394daddb3b17b2b38960c))

### Tests

- **cli**: Add R59 stdout/stderr/exit-code discipline test ([961ed7c](https://github.com/pacharanero/sct/commit/961ed7c4d40928d58edfbc5c58e90769c40808e9))

- **mcp**: Fix comment pointing at bail 'below' when it is above ([2776c4e](https://github.com/pacharanero/sct/commit/2776c4e489aaa55bdbbea2bb2d9275045c6c748f))

## [0.24.4] - 2026-08-28

### Bug fixes

- **serve**: Don't silently skip display check when member absent from DB (R60) ([c696681](https://github.com/pacharanero/sct/commit/c6966819d122012fae1fa0850190b9b85f605822))

- **serve**: Add request body size limit to prevent DoS via unbounded String ([5497b2b](https://github.com/pacharanero/sct/commit/5497b2b8f636766fa06d705b1f504cf7b8619d0d))

### Documentation

- **spec**: Record 2026-08-28 bug audit, queue R60 (validate-code silent display skip) ([0f6566a](https://github.com/pacharanero/sct/commit/0f6566a3046727d9d22c21c359d9289ef9884c2c))

## [0.24.3] - 2026-08-28

### Bug fixes

- **mcp**: Emit `active` in snomed_hierarchy rows (regression from #106) ([2448a8f](https://github.com/pacharanero/sct/commit/2448a8ff9277e6a906ece2a4502951b427c2dce1))

### Build

- **deps**: Bump rmcp ([#111](https://github.com/pacharanero/sct/issues/111)) ([3039685](https://github.com/pacharanero/sct/commit/303968574bf71c79b0a0829d9142ac3c11c76185))

- **deps**: Bump the github-actions-minor-and-patch group with 2 updates ([#112](https://github.com/pacharanero/sct/issues/112)) ([6cde603](https://github.com/pacharanero/sct/commit/6cde603f8dcd76edad7bce9e56aa40b65451eb32))

### Documentation

- **spec**: Mark R57 codelist<->ECL round-trip test as shipped ([bc13a8d](https://github.com/pacharanero/sct/commit/bc13a8d118e860b86a9efdb4aa397ea87d695c35))

- **spec**: Queue R58 (MCP schema conformance) and R59 (CLI I/O discipline) for nightly agents ([ce40e64](https://github.com/pacharanero/sct/commit/ce40e64dc9bf517a1e4f35dc46ba98e5ee0c5825))

### Features

- **serve**: Add R17c CapabilityStatement/metadata conformance test ([839986f](https://github.com/pacharanero/sct/commit/839986fbed684f02b2d83ff4a84f420b640c2f02))

### Other

- Merge pull request #113 from pacharanero/claude/practical-gates-cr1vbw

R17c: spec-derived CapabilityStatement/metadata conformance test ([5316353](https://github.com/pacharanero/sct/commit/5316353726bf37feb11a4930a484bd031467fa20))

- Merge pull request #114 from pacharanero/claude/practical-gates-8ew6eb

test(serve): add R17d OperationOutcome shape conformance for error paths ([c0fca04](https://github.com/pacharanero/sct/commit/c0fca04f5f286e40a64e2c82857705efb314b59a))

- Merge pull request #115 from pacharanero/claude/practical-gates-l018wh

docs(spec): mark R57 codelist<->ECL round-trip test as shipped ([c695292](https://github.com/pacharanero/sct/commit/c6952926d25dcc7c47c47459b5abd279126232dd))

- Merge pull request #116 from pacharanero/claude/practical-gates-1ebp3x

test(mcp): extend output-schema conformance to refset and codelist tools (R58) ([d1d1635](https://github.com/pacharanero/sct/commit/d1d16352567630bcfad5692d45cf6daaf90f35a4))

### Tests

- **serve**: Assert /metadata omits $translate when crossmaps absent (R17c) ([1fef4aa](https://github.com/pacharanero/sct/commit/1fef4aa1179c714cb6c4be3e54b5a4e2ca334260))

- **serve**: Add R17d OperationOutcome shape conformance for error paths ([ed158dd](https://github.com/pacharanero/sct/commit/ed158dddb0839781e11b32d8d9fc8da9addc6858))

- **mcp**: Extend output-schema conformance to refset and codelist tools (R58) ([28d29ba](https://github.com/pacharanero/sct/commit/28d29ba9b7e0cf0c778f01457fa973268d6a3ce1))

## [0.24.2] - 2026-08-24

### Documentation

- **spec**: Capture Aug 2026 assessment, reprioritise roadmap, queue new nightly work ([525a594](https://github.com/pacharanero/sct/commit/525a59424147ff3772b1f88ec23e5f7e56b53078))

### Features

- **serve**: Spec-derived conformance for CodeSystem/$subsumes (R17b-subsumes) ([c6e28ec](https://github.com/pacharanero/sct/commit/c6e28ec3a797ef9211127dd37387a049299aa990))

- **serve**: Spec-derived conformance for ConceptMap/$translate (R17b-translate) ([8690b22](https://github.com/pacharanero/sct/commit/8690b22159486e53fb6479247a89ee0e8cede41d))

### Other

- Merge pull request #107 from pacharanero/claude/tender-mayer-sih0p8

test(serve): add spec-derived $validate-code conformance coverage (R17b-validate-code) ([edcce57](https://github.com/pacharanero/sct/commit/edcce57e64d1c0ccee01177e2a2fb8d3477bd083))

- Merge pull request #109 from pacharanero/claude/tender-mayer-j33e8s

feat(serve): spec-derived conformance for CodeSystem/$subsumes (R17b-subsumes) ([19c0794](https://github.com/pacharanero/sct/commit/19c07949683092faaae9f30d9629a7f8d03fe28e))

- Merge pull request #110 from pacharanero/claude/tender-mayer-mrxwh0

feat(serve): spec-derived conformance for ConceptMap/$translate (R17b-translate) ([71359e6](https://github.com/pacharanero/sct/commit/71359e6c6963e67700be9bda0c5499f06bc10ed5))

### Tests

- **serve**: Add spec-derived $validate-code conformance coverage (R17b-validate-code) ([431bb48](https://github.com/pacharanero/sct/commit/431bb48f90562d2886f24fba3ce42ad05103ffd7))

## [0.24.1] - 2026-08-22

### Bug fixes

- **mcp**: Declare `active` in list-tool output schemas ([#106](https://github.com/pacharanero/sct/issues/106)) ([31e2704](https://github.com/pacharanero/sct/commit/31e27043c55f8d7be4fadbd782834443b07de975))

### Documentation

- Surface all install options on the home page, streamline Windows install ([c148cd5](https://github.com/pacharanero/sct/commit/c148cd559feafa2cc2816b2db9f00bb0d6d31d48))

- **spec**: Add Windows code-signing plan, link from roadmap R35/R37 ([e479bd6](https://github.com/pacharanero/sct/commit/e479bd61a4d4cc242786478c87916a43016412ec))

- Point release-announcement convention at the home-page install anchor ([d11907a](https://github.com/pacharanero/sct/commit/d11907a806cadddd41d3d0a41cb2961b45927310))

### Other

- Merge pull request #105 from pacharanero/claude/tender-mayer-j4unt4

test(serve): spec-derived CodeSystem/$lookup conformance (R17b-lookup) ([ddc52a2](https://github.com/pacharanero/sct/commit/ddc52a21efcc15b91c2a658315d56c366ea92a37))

- Merge pull request #108 from pacharanero/fix/mcp-active-output-schema

fix(mcp): declare `active` in list-tool output schemas ([#106](https://github.com/pacharanero/sct/issues/106)) ([db082df](https://github.com/pacharanero/sct/commit/db082df77df446f74f789002ef21896aab54b20e))

### Tests

- **serve**: Add spec-derived CodeSystem/$lookup conformance coverage (R17b-lookup) ([ede4236](https://github.com/pacharanero/sct/commit/ede4236871d391d157a4aa6abbf44d9f23ade483))

## [0.24.0] - 2026-08-20

### Bug fixes

- **serve**: Reject duplicate ValueSet canonical URLs ([8c104ff](https://github.com/pacharanero/sct/commit/8c104ffe69f2beadd8755536e052242e740cf487))

- **ecl**: Tighten compression cover selection ([3579859](https://github.com/pacharanero/sct/commit/3579859d4dac9bbe5dc17c42f266c5e2a75061ce))

### Build

- **deps**: Bump taiki-e/install-action ([#102](https://github.com/pacharanero/sct/issues/102)) ([34a163b](https://github.com/pacharanero/sct/commit/34a163b73597c9fbb0673e3fa086195e8bc3fe8d))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 5 updates ([#101](https://github.com/pacharanero/sct/issues/101)) ([efce781](https://github.com/pacharanero/sct/commit/efce7815c20d9455bc731c56c2c0ce150afa5bce))

### Documentation

- Queue R17b FHIR conformance extensions for nightly agents ([61d898c](https://github.com/pacharanero/sct/commit/61d898c331ffc683fbb2f67455c2fd2545ee9787))

### Features

- **serve**: Stored-ValueSet canonical URL override and status filter (R16) ([1671270](https://github.com/pacharanero/sct/commit/1671270fc406a2a86915d68ad7c963c029bfc066))

- **ecl**: Finish set-to-ECL compression (R12) ([6faa9ac](https://github.com/pacharanero/sct/commit/6faa9acb0ec052930fb4d8b7f7ecab4d75d46b14))

- **embed**: Add model-aware embedding profiles (R56) ([3aa5772](https://github.com/pacharanero/sct/commit/3aa577206118e4931cc2ee34b148469ff308beff))

- **bench**: Add semantic retrieval baseline (R15) ([3398020](https://github.com/pacharanero/sct/commit/3398020b61dac4c58cd79e9fa748f67e02a75816))

### Other

- Merge pull request #103 from pacharanero/claude/tender-mayer-kutuv4

feat(serve): stored-ValueSet canonical URL override and status filter (R16) ([4be0b2d](https://github.com/pacharanero/sct/commit/4be0b2df52fb41dcc3b234ca4b6f3a9ff27184dc))

- Merge branch 'main' into review/pr-104 ([3457c66](https://github.com/pacharanero/sct/commit/3457c66245ee12c3490e14ae84d325050bd139d4))

- Merge pull request #104 from pacharanero/claude/tender-mayer-u43gqm

feat(ecl): finish set-to-ECL compression (R12) ([768b25c](https://github.com/pacharanero/sct/commit/768b25c44cb8455af946d753bba2ce87129fb5d2))

## [0.23.2] - 2026-08-17

### Bug fixes

- **serve**: Match designation token systems strictly ([2c71b4c](https://github.com/pacharanero/sct/commit/2c71b4cea643f51f375b8d7d287a61be780ad56f))

- **serve**: Avoid unsafe SNOMED version metadata ([795e683](https://github.com/pacharanero/sct/commit/795e6830664e8b9f1094928fa250536351f4bfd2))

- **lookup**: Show real terms for parents and attributes in text output ([9c6a19d](https://github.com/pacharanero/sct/commit/9c6a19dd5e590f10a2187bad1a7d7ac3a69425f0))

### CI

- Refresh rust toolchain action pin ([c751276](https://github.com/pacharanero/sct/commit/c7512761568aa56008577b7de23e65f55f9fa0db))

### Documentation

- **serve**: Document the excludeNested $expand disposition (R16) ([0336665](https://github.com/pacharanero/sct/commit/0336665506303194e277d00e69027578706d5c68))

- **spec**: Add exploratory OMOP/OHDSI terminology adapter design (R55) ([2c02ce3](https://github.com/pacharanero/sct/commit/2c02ce38929b29accbc80c125e24f940d08eaf69))

### Features

- **serve**: Honour the $expand designation filter parameter (R16) ([25a11c0](https://github.com/pacharanero/sct/commit/25a11c01bc2fdb3c7c2b6209887b33b6bfd1026f))

- **serve**: Add CodeSystem resource read (R16) ([bb69f1a](https://github.com/pacharanero/sct/commit/bb69f1adbac0f5dd80a083294564658aa6b59013))

### Other

- Merge pull request #98 from pacharanero/claude/tender-mayer-qyp9bm

feat(serve): honour the $expand designation filter parameter (R16) ([200dfc3](https://github.com/pacharanero/sct/commit/200dfc3aadcf630b15d2c5b4d15e05784adf36cf))

- Merge pull request #99 from pacharanero/claude/tender-mayer-b4tjsb

docs(serve): document the excludeNested $expand disposition (R16) ([3d64859](https://github.com/pacharanero/sct/commit/3d648591bd05b19e0c570ade6cb62394e1d7a70d))

- Merge pull request #100 from pacharanero/claude/tender-mayer-zg0qbp

feat(serve): add CodeSystem resource read (R16) ([c06ef2a](https://github.com/pacharanero/sct/commit/c06ef2a483298392114de8a82e241d3c968a2423))

## [0.23.1] - 2026-08-14

### CI

- **release**: Install targets on pinned toolchain ([06f4b52](https://github.com/pacharanero/sct/commit/06f4b527317a6e15bd304ebb35450fa485354c76))

## [0.23.0] - 2026-08-14

### Bug fixes

- **sdk**: Tolerate NULL definition_status; validate R26 against the fixture ([f9d7221](https://github.com/pacharanero/sct/commit/f9d7221553bd0ba7f09b6238c44796091f7000d1))

- **ci**: Make the pinned toolchain build cleanly ([291a2d0](https://github.com/pacharanero/sct/commit/291a2d04ac43cab3dd3258c7064b5f84425a93c2))

- **serve**: Bound and cancel server-side ECL expansion (R53) ([fc5f610](https://github.com/pacharanero/sct/commit/fc5f610141dc40dc591bf809a0127361ae6fa86f))

- **serve**: Bound the expand fast path and per-id hop loops too ([74d0ba6](https://github.com/pacharanero/sct/commit/74d0ba6e73d18739b39b04b45db6e666ff039b08))

- **bench**: Require an absolute floor before calling a change a regression ([cab336a](https://github.com/pacharanero/sct/commit/cab336ad11acd2db233522c3ad1df33afe7f2d97))

- **serve**: Report the real ConceptMap/$translate equivalence (R11) ([655b324](https://github.com/pacharanero/sct/commit/655b3240d95e6682bca1f500e34cf0067e85c077))

- **mapping**: Silence dead_code on correlation for non-serve builds ([40c7ae5](https://github.com/pacharanero/sct/commit/40c7ae5ee33401dda8bee5ea9993bfc74829032e))

- **serve**: Emit real designation objects on ValueSet/$expand (R16) ([c2320ea](https://github.com/pacharanero/sct/commit/c2320ea55fe35b766c9371384bfbf1c69980f64f))

- **serve**: Stop unrecognised $expand urls expanding the whole code system ([2c317cb](https://github.com/pacharanero/sct/commit/2c317cb019851ea1f6bcf31e5cf3c4a2240b6ebb))

- **serve**: Refuse $expand input instead of silently expanding everything ([fd21772](https://github.com/pacharanero/sct/commit/fd217729c1465dd89abf34736a97bf1f2eee8df7))

### Build

- Pin a rustc floor so agent sandboxes can build bundled SQLite ([744df98](https://github.com/pacharanero/sct/commit/744df98c79f3d13477f8b943df71357b84ce14a8))

- **deps**: Bump the routine-minor-and-patch group across 2 directories with 5 updates ([#94](https://github.com/pacharanero/sct/issues/94)) ([4622759](https://github.com/pacharanero/sct/commit/4622759998943692d93446847ec3476aa65aa65d))

- **deps**: Bump the github-actions-minor-and-patch group with 3 updates ([#93](https://github.com/pacharanero/sct/issues/93)) ([cf27e7b](https://github.com/pacharanero/sct/commit/cf27e7b8b1f82f9568575dde677b6bf47085a4d7))

### CI

- Fail the build when a docs page is missing from the nav ([fc24296](https://github.com/pacharanero/sct/commit/fc24296ef09168a2263bb4f94e7e5d8e979bd7aa))

### Documentation

- **agents**: Formalise sct release-announcement format and dsc posting ([a2b326a](https://github.com/pacharanero/sct/commit/a2b326a164e019c4e734b4e11f508d4b356f7a35))

- **spec**: Add sct-lens system-wide terminology lookup spec (R54) ([3bcd6ae](https://github.com/pacharanero/sct/commit/3bcd6ae81e41b66718d9d218206bc6ff633e6824))

- **roadmap**: Add a nightly-agent queue; drop completed R10 ([ef41eda](https://github.com/pacharanero/sct/commit/ef41eda8da5eb11bd372a2eb85e33618e0547bea))

- Retire the transcode and crosswalk rename stubs ([7441d26](https://github.com/pacharanero/sct/commit/7441d26f92c591a58bbf5779ab55fa46edbf1642))

### Features

- **lookup**: Validate SCTID check digits with the Verhoeff algorithm ([3699807](https://github.com/pacharanero/sct/commit/3699807e9be0d4aa3bbf73b534c71c6f3a9b0c45))

- **sdk**: Compute proximal primitive supertypes (R26) ([18fb5ac](https://github.com/pacharanero/sct/commit/18fb5acf65223f903a3b96bd1fe2b3247eb7ff96))

- **sdk**: Surface why a concept was retired and what replaces it (R11) ([bac923c](https://github.com/pacharanero/sct/commit/bac923c2d4bf52291c3b7ab217879e5be5618255))

- **search**: Flag retired concepts in search results (R11) ([5f0ca8a](https://github.com/pacharanero/sct/commit/5f0ca8a124b9218379e12a39b7ccd540e6cd3153))

- **search**: Add --status to filter concepts by lifecycle state (R11) ([0b618f8](https://github.com/pacharanero/sct/commit/0b618f895bda0d3ba7a049b5b1c6cfd189231b5f))

- **refset**: Flag retired concepts in reference set output (R11) ([4730b3e](https://github.com/pacharanero/sct/commit/4730b3eb1987b27fbb2a6d210857c74ce4bfcb08))

- **bench**: Ship sct bench, a user-facing self-benchmark (R52) ([f6d54af](https://github.com/pacharanero/sct/commit/f6d54af7b49fdbc375e158d84a425d230723dc4b))

- **serve**: Add activeOnly to ValueSet/$expand (R16) ([cb4605d](https://github.com/pacharanero/sct/commit/cb4605d2de57f12ff9b0310d7b7b32f69552218a))

- **fst,embed**: Propagate active status into derived artefacts (R11) ([71ece85](https://github.com/pacharanero/sct/commit/71ece8507db088129a297e81a80397867e5f34c5))

- **serve**: Resolve and report displayLanguage on ValueSet/$expand (R16) ([c3cd08a](https://github.com/pacharanero/sct/commit/c3cd08ae66186373e8dc8982adcf86b17432ce57))

- **history**: Add sct history for the coherent inactive-concept view (R11) ([8612cc5](https://github.com/pacharanero/sct/commit/8612cc56509e51006b4a391e30078e4cfa8bcadc))

- **serve**: Honour check-system-version on ValueSet/$expand (R16) ([4e5e513](https://github.com/pacharanero/sct/commit/4e5e513fde672d841936c19a1859d89127e8440b))

- **serve**: Honour includeDefinition on ValueSet/$expand (R16) ([261dffb](https://github.com/pacharanero/sct/commit/261dffba099a08b05bb3adf18704e8509c5ff1da))

### Other

- Merge pull request #91 from pacharanero/claude/tender-mayer-of0oe7

feat(sdk): compute proximal primitive supertypes (R26) ([4d0186f](https://github.com/pacharanero/sct/commit/4d0186f43b8afb80a1b4911ed1d1a97ef29e830a))

- Merge pull request #92 from pacharanero/claude/tender-mayer-fcbjyo

fix(serve): bound and cancel server-side ECL expansion (R53) ([ed595da](https://github.com/pacharanero/sct/commit/ed595da2eb0cd846d9f5bad40c882cbf4938c9ee))

- Merge pull request #95 from pacharanero/claude/tender-mayer-rh3eqo

feat(bench): ship sct bench, a user-facing self-benchmark (R52) ([7dfbf34](https://github.com/pacharanero/sct/commit/7dfbf34d48ba155933cf191cb4eab1fefa44537c))

- Merge pull request #96 from pacharanero/claude/tender-mayer-gkyk2q

feat(serve): add activeOnly to ValueSet/$expand (R16) ([e1f5011](https://github.com/pacharanero/sct/commit/e1f501172a82fea52efbe9facb69dac9d5ee7008))

- Merge pull request #97 from pacharanero/claude/tender-mayer-u3ii2f

feat(serve): resolve and report displayLanguage on ValueSet/$expand (R16) ([48369fd](https://github.com/pacharanero/sct/commit/48369fd4854ea29175dea495781efe43b5bd37bc))

### Tests

- **paths**: Hold ENV_LOCK while asserting tilde delegation ([3f8b71f](https://github.com/pacharanero/sct/commit/3f8b71f9b9c1823f7fa70917020b8b39257279f1))

- **serve**: Add spec-derived $expand conformance coverage (R17b) ([bfa3c60](https://github.com/pacharanero/sct/commit/bfa3c60c82ecb856eb0582afd2dbacffc903735d))

## [0.22.0] - 2026-08-07

### Bug fixes

- **trud**: Fsync downloaded file before persisting (R45) ([b225259](https://github.com/pacharanero/sct/commit/b225259558113d37aefbfee901b17cd3b1505c35))

- **serve**: Warn on non-loopback bind (R44) ([22a1e88](https://github.com/pacharanero/sct/commit/22a1e880678dd3dac55119d103e0fcaafd93c59c))

- **serve**: Inspect the bound listener address ([1e1cfb6](https://github.com/pacharanero/sct/commit/1e1cfb653a2a2f3215c7c8de07798d9496d1f864))

- **trud**: Warn when API key is passed on command line ([e8b9c03](https://github.com/pacharanero/sct/commit/e8b9c031ec60070f0b7c495cf088706ee8b8c262))

- **ci**: Refresh downstream SDK lockfile ([773e9f5](https://github.com/pacharanero/sct/commit/773e9f5f2a1cdd877fec2f9debfd3117bbea8cf7))

### Build

- **deps**: Bump the github-actions-minor-and-patch group with 2 updates ([#86](https://github.com/pacharanero/sct/issues/86)) ([ff06035](https://github.com/pacharanero/sct/commit/ff0603552cddc0b5a24e68e9d392407e0f44aac6))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 3 updates ([#85](https://github.com/pacharanero/sct/issues/85)) ([2f2cbee](https://github.com/pacharanero/sct/commit/2f2cbee6dc80045f17382a6e3cda0febeded670e))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 3 updates ([#85](https://github.com/pacharanero/sct/issues/85)) ([b377562](https://github.com/pacharanero/sct/commit/b37756289af5a4a66f07bf5e4f6571d6855ad2a2))

### Documentation

- **benchmarks**: Add OnePlus 13 (Termux) pipeline timings ([9ab9007](https://github.com/pacharanero/sct/commit/9ab9007f8c27f2fba4b1f1070be541a84f2cce75))

- **benchmarks**: Correct OnePlus 13 hardware spec ([50bff2b](https://github.com/pacharanero/sct/commit/50bff2bd41785a46658aa1561ea4c491726df4e5))

- **spec**: Separate `sct bench` from the comparative runner (R52) ([73f7bbe](https://github.com/pacharanero/sct/commit/73f7bbe2205849639fc0d6be144eee8753e8af2f))

- Refresh command coverage and benchmark figures ([ca9ddb0](https://github.com/pacharanero/sct/commit/ca9ddb0cb3fb41de12e1eae7a607f5b77ae6f948))

- Finish benchmark and codelist refresh ([eb53af0](https://github.com/pacharanero/sct/commit/eb53af0d92386e5e455a3c72e3cbbaaf0d0102f2))

- Add FST/search-internals diagram with worked SNOMED examples (R19) ([bcce813](https://github.com/pacharanero/sct/commit/bcce8133ca17a5824378556efbad2696841c5e20))

- **fst**: Correct search internals claims ([cb29764](https://github.com/pacharanero/sct/commit/cb2976494140de94d09021cb46eaf91994be0951))

- **fst**: Align design record with v2 format ([1890fae](https://github.com/pacharanero/sct/commit/1890fae3a58fbbcf30ff542822670f25a28e61c8))

- Add a concise SNOMED CT primer (R18) ([d658ffb](https://github.com/pacharanero/sct/commit/d658ffba7240117d22bbc2061c2f6173667e1dfe))

- **primer**: Correct terminology details ([2ed20ef](https://github.com/pacharanero/sct/commit/2ed20ef61635dc371aacc8af6d2239e46b4415d3))

### Features

- **mcp**: Migrate server to rmcp ([c5f12d4](https://github.com/pacharanero/sct/commit/c5f12d444e6e163e8a3765ac3e09cd4bf7d3a42b))

- Complete composable batches and TCT fallback ([d7ffcf3](https://github.com/pacharanero/sct/commit/d7ffcf3f6487ab638c1ea2ad89cb889c08e30945))

- **rf2**: Preserve payload refsets losslessly ([a8f1cb3](https://github.com/pacharanero/sct/commit/a8f1cb3dc2d8b252b2d0d35c36f966854f089153))

- **codelist**: Wire sct ecl compress into codelist export --format ecl ([44c8b3c](https://github.com/pacharanero/sct/commit/44c8b3cc3b79751961e15b9f694f9afb2c3b455a))

### Other

- Merge pull request #83 from pacharanero/claude/tender-mayer-2ydqu0

fix(trud): fsync downloaded file before persisting (R45) ([895ae72](https://github.com/pacharanero/sct/commit/895ae726c604a8ee197b8681a1422cb2378b3e71))

- Merge pull request #84 from pacharanero/claude/tender-mayer-8orxz2

fix(serve): warn on non-loopback bind (R44) ([6708f4f](https://github.com/pacharanero/sct/commit/6708f4f6359e0ad114cb9cc36ed7db5310be9090))

- Merge pull request #88 from pacharanero/claude/tender-mayer-3lvwp4

docs: add FST/search-internals diagram with worked SNOMED examples (R19) ([24bf397](https://github.com/pacharanero/sct/commit/24bf39799a9a9c766801e963d00851eaf7f73e36))

- Merge pull request #89 from pacharanero/claude/tender-mayer-gbqy4p

docs: add a concise SNOMED CT primer (R18) ([058c83f](https://github.com/pacharanero/sct/commit/058c83ff85241c8649db49037bd045d5ad3528b1))

- Merge pull request #90 from pacharanero/claude/tender-mayer-6apczd

feat(codelist): wire sct ecl compress into codelist export --format ecl ([297079a](https://github.com/pacharanero/sct/commit/297079a5d240ce25a430a1d0932cf0520fc0038c))

### Tests

- **codelist**: Assert ECL export/re-import round-trips a codelist's active set ([a34db1b](https://github.com/pacharanero/sct/commit/a34db1b17ee1015d9161fe87cbc5a75af9a48b31))

## [0.21.0] - 2026-07-31

### Bug fixes

- **ecl**: Cap parser recursion depth to prevent stack overflow (R40) ([5314a9d](https://github.com/pacharanero/sct/commit/5314a9d65e1a02b128e159d5a065a7cb2d8769f8))

- **ecl**: Bound flat expression chains ([1310b84](https://github.com/pacharanero/sct/commit/1310b841ca3695f95fca1eb28fa12d01c723f554))

- **trud**: Redact API key from transport-error output ([d4608f4](https://github.com/pacharanero/sct/commit/d4608f401d24adf43d94847c9b443e30406f19dd))

- **mcp**: Validate Content-Length header and cap message size (R42) ([fc492a7](https://github.com/pacharanero/sct/commit/fc492a72b1f4caf85c4946c9ec224a069b3bb5df))

- **mcp**: Answer malformed JSON-RPC instead of dropping it; bound line reads ([11c6956](https://github.com/pacharanero/sct/commit/11c69564f91133b013bf23afbcee98c143e9cd43))

- **read2**: Cap decompressed zip entry size to prevent zip-bomb OOM (R43) ([b37eed3](https://github.com/pacharanero/sct/commit/b37eed32c5b7697c5c1344975d99044c15abfdf4))

### Build

- **deps**: Bump actions/setup-python from 6.3.0 to 7.0.0 ([#77](https://github.com/pacharanero/sct/issues/77)) ([c591d08](https://github.com/pacharanero/sct/commit/c591d081eefec31df0d1b222ed4a10bafc0ea178))

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 3 updates ([#75](https://github.com/pacharanero/sct/issues/75)) ([2a8be8c](https://github.com/pacharanero/sct/commit/2a8be8c1a1732416c5e18facbe910ec2b631c96b))

- **deps**: Bump the github-actions-minor-and-patch group with 2 updates ([#76](https://github.com/pacharanero/sct/issues/76)) ([749eede](https://github.com/pacharanero/sct/commit/749eedebc655cfc4877b3e2541567bd89818b376))

### Documentation

- **benchmarks**: Add Raspberry Pi 5 comparison and re-benchmark Lenovo with sct 0.20.1 ([5bf4f54](https://github.com/pacharanero/sct/commit/5bf4f5494359e219ee13524bb2a3f1ea875da498))

- **trud**: Correct the unevidenced maintenance-window claim ([1a1d833](https://github.com/pacharanero/sct/commit/1a1d833fbf17941c10e18e6767412b2730d46c9a))

- Add an Android (Termux) page covering the static-musl DNS limit ([d9772f6](https://github.com/pacharanero/sct/commit/d9772f6082240101458d18ec6b10840190faab64))

### Features

- **trud**: Add `sct trud auth` to store the API key in the config file ([2094017](https://github.com/pacharanero/sct/commit/20940170d93303a7b0da74a1a10f127e3dbe76d8))

- **trud**: Point at the Termux DNS limitation when there is no resolv.conf ([6a98963](https://github.com/pacharanero/sct/commit/6a98963b7767a5e6a55f11a1c5f9a814231741b2))

- **cli**: Name every build artefact after its input **[breaking]** ([44c06ad](https://github.com/pacharanero/sct/commit/44c06ade7b03c2fe6cdbd22dc700a225550ce97c))

### Other

- Merge pull request #74 from pacharanero/claude/tender-mayer-65pkn8

fix(ecl): prevent stack overflows from pathological input (R40) ([d3817d2](https://github.com/pacharanero/sct/commit/d3817d2c72ac7b8ce19b089fa7dfdf4df3301db7))

- Merge pull request #78 from pacharanero/claude/tender-mayer-8xrzvv

fix(trud): redact API key from transport-error output ([8b5f5b4](https://github.com/pacharanero/sct/commit/8b5f5b452c4d28dd1b1933d758b47654e98d255c))

- Merge pull request #79 from pacharanero/claude/tender-mayer-2pw8mb

fix(mcp): validate Content-Length header and cap message size (R42) ([383c832](https://github.com/pacharanero/sct/commit/383c832e151c31ec9b5d8e074116a7dc43f5794a))

- Merge pull request #80 from pacharanero/feat/trud-auth

feat(trud): add `sct trud auth` to store the API key in the config file ([919507a](https://github.com/pacharanero/sct/commit/919507a1b1fd2be29e1a85f2ba733e880c622506))

- Merge pull request #81 from pacharanero/claude/tender-mayer-rwqg3l

fix(read2): cap decompressed zip entry size to prevent zip-bomb OOM (R43) ([950bc04](https://github.com/pacharanero/sct/commit/950bc046c2a7f2e365e98d9c701846bae08feb1f))

- Merge pull request #82 from pacharanero/feat/propagate-artefact-names

feat(cli)!: name every build artefact after its input ([d3a11b3](https://github.com/pacharanero/sct/commit/d3a11b3c1bab1c641996a852e99260fb38948bda))

## [0.20.1] - 2026-07-27

### Bug fixes

- **python**: Accept Windows wheel licence endings ([ceec731](https://github.com/pacharanero/sct/commit/ceec7318a2a281160acebe945a5134cea07d15df))

- **size**: Fall back to recursive CTE when TCT table is missing (R8) ([9e61610](https://github.com/pacharanero/sct/commit/9e61610d66d5a31890b2d47d11ca70b461d9c305))

- **size**: Normalize self-inclusive TCT counts ([324f42c](https://github.com/pacharanero/sct/commit/324f42ce3641ae45e8e49a91cd7c6daefcfad272))

- **ndjson**: Target provenance fingerprint field ([c89e011](https://github.com/pacharanero/sct/commit/c89e011cfa8779e21b2afd085a252aaadfb6347a))

### Documentation

- **sdk**: Mark Python bindings shipped (R2) ([9fa006c](https://github.com/pacharanero/sct/commit/9fa006c12520a251e8a6537525775b9f23f57f0c))

- **roadmap**: Record 2026-07-25 stability/security bug audit as R39-R47 ([5375470](https://github.com/pacharanero/sct/commit/5375470c164838c25f1138d90983befc27f14b2b))

- **benchmarks**: Specify typed benchmark runner ([b2ca527](https://github.com/pacharanero/sct/commit/b2ca527b12a07cfb3f9fe14998b4dca50be122fa))

- **benchmarks**: Record ndjson memory reduction ([ece636f](https://github.com/pacharanero/sct/commit/ece636f8f1fdd00013ceb0736c3589ce8114467d))

### Features

- **info**: Unify sct info output with shared --format (R5) ([b4c2f84](https://github.com/pacharanero/sct/commit/b4c2f840b8028c6cacf0a7261b65ff6843fba7a7))

### Other

- Merge pull request #72 from pacharanero/claude/tender-mayer-5gt2o6

fix(size): fall back to recursive CTE when TCT table is missing (R8) ([006e43e](https://github.com/pacharanero/sct/commit/006e43ee0e1001d41da187b584ae958e222d4c3b))

- Merge pull request #73 from pacharanero/claude/tender-mayer-7vif1w

feat(info): unify sct info output with shared --format (R5) ([61ab325](https://github.com/pacharanero/sct/commit/61ab3255621ff9eff5399dc35dde1d0c351777ee))

### Performance

- **ndjson**: Stream RF2 loading and record writing to cut peak memory ([8554aad](https://github.com/pacharanero/sct/commit/8554aadec9c23454582ac612d7b4f978be9ae787))

## [0.20.0] - 2026-07-24

### Bug fixes

- **cli**: Exit non-zero on single-lookup miss (R4) **[breaking]** ([d34f7fc](https://github.com/pacharanero/sct/commit/d34f7fc7fafc6aeaa1309c41b86f183023d01e45))

- **cli**: Complete stdout contracts (R4) ([4b86e68](https://github.com/pacharanero/sct/commit/4b86e68589eb4dc943b3ecaa533d4cf806ba3a97))

### Build

- **deps**: Bump the routine-minor-and-patch group across 1 directory with 3 updates ([#69](https://github.com/pacharanero/sct/issues/69)) ([aff7c2a](https://github.com/pacharanero/sct/commit/aff7c2adc7ddb6cd818c3e36fe4d9dab38444004))

### Documentation

- **gui**: Specify clinical knowledge atlas (R38) ([d788dc9](https://github.com/pacharanero/sct/commit/d788dc9f51370b6a2ab1a863a62ac0b8ed10cef4))

### Features

- **python**: Add local SNOMED SDK bindings (R2) ([a505ee6](https://github.com/pacharanero/sct/commit/a505ee6d36a7227958a9737f1f28495c2599a605))

- **mcp**: Add direct terminology mapping (R9) ([2ccdb4a](https://github.com/pacharanero/sct/commit/2ccdb4a4da56680fa8f7dad565077af6e3af67b5))

- **python**: Prepare sct-py release (R2) ([9ab6de1](https://github.com/pacharanero/sct/commit/9ab6de119cb75ef9fd2f52ed954abe0b52bf3326))

### Other

- Merge pull request #70 from pacharanero/claude/tender-mayer-qsvw5j

fix(cli)!: exit non-zero on single-lookup miss (R4) ([db897a8](https://github.com/pacharanero/sct/commit/db897a897bc232788380ca11bcc304b3e89cdf4e))

- Merge pull request #71 from pacharanero/feat/r2-python-publish

feat(python): prepare sct-py release (R2) ([7ad52d7](https://github.com/pacharanero/sct/commit/7ad52d7b7942bf0bf08d8681de554b89e2d77c50))

### Refactor

- **fmt**: Consolidate human-readable output (R6) ([#68](https://github.com/pacharanero/sct/issues/68)) ([aa1c88c](https://github.com/pacharanero/sct/commit/aa1c88c9ad8b774430e819666285153d17de2b76))

## [0.19.1] - 2026-07-22

### Bug fixes

- **release**: Forward AUR repository secret ([f118726](https://github.com/pacharanero/sct/commit/f1187263d50c97a0fbdc2f52bcc9f57f5994e11a))

- **release**: Grant OIDC to release workflow ([93e8276](https://github.com/pacharanero/sct/commit/93e8276a75eaf320de6fb141eeb39c809e61827a))

### Build

- **deps**: Bump the routine-minor-and-patch group with 17 updates ([#67](https://github.com/pacharanero/sct/issues/67)) ([c3e269d](https://github.com/pacharanero/sct/commit/c3e269d0bdcfabd2e86bf6e5507ff1ba68971bab))

### CI

- **release**: Use crates.io trusted publishing ([c0e769e](https://github.com/pacharanero/sct/commit/c0e769e286097e31430bae11e75b17264df481fe))

### Documentation

- **release**: Add OHH announcement reminder ([8382710](https://github.com/pacharanero/sct/commit/838271067b67257bf4be152a69c3738e8485caaa))

## [0.19.0] - 2026-07-22

### Bug fixes

- **sayt**: Filter KeyEventKind::Press (same Windows double-keypress bug as tui) ([07f3e80](https://github.com/pacharanero/sct/commit/07f3e801be17841757da8e00d59e57441dae96b6))

- **db**: Open read commands with true read-only flags (R70) ([a25b2bb](https://github.com/pacharanero/sct/commit/a25b2bbbc09ad69f3caccb652ca25e2dc987d7cb))

- **trud**: Reject unsafe archive filenames (R71) ([d62c0dd](https://github.com/pacharanero/sct/commit/d62c0dd8c474f5494d0504b1bf9d368b11abc761))

- **serve**: Harden expansion pagination (R72) ([abc1e9e](https://github.com/pacharanero/sct/commit/abc1e9e029a726627bab03e37221d12cb06892b7))

- **serve**: Bound requests and batch bundles (R73) ([e9acd50](https://github.com/pacharanero/sct/commit/e9acd5037770cbe682cf9f176d879d0412720586))

- **trud**: Use unique temporary downloads (R74) ([a6d8420](https://github.com/pacharanero/sct/commit/a6d8420b91b8a25fa4367a6edc0390acb08aa222))

- **db**: Propagate schema probe errors (R75) ([d613057](https://github.com/pacharanero/sct/commit/d613057a94945ec93451587a45e518ad2aef9d34))

- **fst**: Validate terms side-table bounds (R76) ([1b2b28a](https://github.com/pacharanero/sct/commit/1b2b28a39099e4ba3a2c33add241509e73682716))

### Build

- **deps**: Bump softprops/action-gh-release from 3.0.1 to 3.0.2 ([#64](https://github.com/pacharanero/sct/issues/64)) ([b9015cc](https://github.com/pacharanero/sct/commit/b9015cc3b4bc3209a4a7e281a2aa8b3b235d4577))

### CI

- Harden workflows and dependency updates ([1628278](https://github.com/pacharanero/sct/commit/16282789eba45d5d789827a7deb1867cfef21bd1))

### Documentation

- Add AGENTS.md and spec/adding-a-command.md ([a3b1087](https://github.com/pacharanero/sct/commit/a3b10876fb5cf4bb7dd091bac0e111c56c5f0ed3))

- **roadmap**: Add in-memory subsumption index perf candidate (R81) ([ad4b6c1](https://github.com/pacharanero/sct/commit/ad4b6c1cce155cc9adaa1de57315fecdc8113fe0))

- Add performance and tuning reference page ([35403c0](https://github.com/pacharanero/sct/commit/35403c0d43e4cee87fa339e72e7f2ecd0676ffe8))

- **roadmap**: Add CLI stdin + TCT-hint consistency items (R82, R83) ([96d1ac7](https://github.com/pacharanero/sct/commit/96d1ac755430ed042989e2100ebe99f041df03e0))

- **roadmap**: Prioritise SDK and reset active plan ([0b88962](https://github.com/pacharanero/sct/commit/0b889622e903171585d06bb4796ba8a015d13acf))

### Features

- **refset**: Add compare and profile subcommands (R44) ([#61](https://github.com/pacharanero/sct/issues/61)) ([8c2b638](https://github.com/pacharanero/sct/commit/8c2b63812bf8005cc2ad7b962ed21d311f7b0c99))

- **mcp**: Expose refset compare/profile as MCP tools (R44) ([#65](https://github.com/pacharanero/sct/issues/65)) ([b3da789](https://github.com/pacharanero/sct/commit/b3da789e0fd65af6391fcb3ccbcad95ff4a43146))

- **sdk**: Ship Rust SDK facade ([46bb2fd](https://github.com/pacharanero/sct/commit/46bb2fd040e97bc6f9b709af99589edfea49a0a9))

### Other

- Fix TUI double keypresses on Windows ([a54d679](https://github.com/pacharanero/sct/commit/a54d679e08d0cd60a359b9739e1e2e37570da336))

## [0.18.8] - 2026-07-16

### Bug fixes

- **tests**: Make codelist CLI test hermetic + REUSE-annotate snapshots ([d851e7b](https://github.com/pacharanero/sct/commit/d851e7b7b9283f88662b2009af19a8bc9ac67aec))

### CI

- Add report-only coverage job via cargo-llvm-cov (R23) ([bd04c75](https://github.com/pacharanero/sct/commit/bd04c7509426128749b15d4f4424bc782ea4af22))

### Chores

- **release-tooling**: Harden s/version++ gate (reuse lint + isolated env) ([5501a5a](https://github.com/pacharanero/sct/commit/5501a5aa6a9733d404dd9e5db99e484ee2512710))

## [0.18.7] - 2026-07-16

### Bug fixes

- **ci**: Forward secrets to AUR workflow ([403529b](https://github.com/pacharanero/sct/commit/403529b4b42ff79aeda303ee51e3cd1ece641411))

### Documentation

- Link AUR package ([bfa9f67](https://github.com/pacharanero/sct/commit/bfa9f6726cc847d52dc26ebfee106ff6ceb91837))

### Tests

- **mcp**: Exercise sct mcp tool handlers end-to-end (R16) ([1a91500](https://github.com/pacharanero/sct/commit/1a91500f0a274b28914f5b5a058271664898e7d8))

- **cli**: Add assert_cmd CLI contract tests (R18) ([94fd8e8](https://github.com/pacharanero/sct/commit/94fd8e8e351e4bc4f15baa9df871f1d978199dd8))

- **trud**: Wiremock network-layer tests for sct trud (R19) ([ab96c0e](https://github.com/pacharanero/sct/commit/ab96c0e8306dd482690550f894b11b8eacf224ca))

- **embed**: Hermetic embed+semantic smoke test via mocked Ollama (R17) ([56fb960](https://github.com/pacharanero/sct/commit/56fb960c6be493910f9624f1ff0dd614050d1dee))

- **snapshots**: Insta snapshots for info/diff/trud list output (R21) ([ffde17a](https://github.com/pacharanero/sct/commit/ffde17ae78f4c9b96705619b620810d93dc841f7))

## [0.18.6] - 2026-07-15

### Bug fixes

- **ci**: Validate AUR binary version output ([f79602b](https://github.com/pacharanero/sct/commit/f79602bcecc865c1bcb0dac62e8455bfbb584e42))

### CI

- **release**: Publish sct-rs-bin to AUR ([e24f058](https://github.com/pacharanero/sct/commit/e24f0580bd652a47ed2b455437fbe5ee5df1327f))

### Documentation

- Add adaptive sct branding ([45bd295](https://github.com/pacharanero/sct/commit/45bd2959196b70592e8955e31dccbe129331b4ec))

### Features

- **diagram**: Complete R39 definition diagrams ([54da42a](https://github.com/pacharanero/sct/commit/54da42acfeffde3868030d2162e624f2a2bc10ad))

### Other

- Update Cargo.lock to 0.18.5 ([bcf2f8f](https://github.com/pacharanero/sct/commit/bcf2f8fbb17ff5edcb800988ad48cb335c368b1a))

## [0.18.5] - 2026-07-14

### Bug fixes

- **ci**: Grant packages:write to auto-tag so the GHCR mirror validates ([6c6f60a](https://github.com/pacharanero/sct/commit/6c6f60a81ead6c35dc4cd911bbf5327306e5430a))

### Build

- Publish image to GHCR + add a Nix flake (R10, R15) ([32a3226](https://github.com/pacharanero/sct/commit/32a322683896f71058dbb13f016e61ab919d62f8))

### CI

- Add a Nix flake build check (keeps R15 honest) ([45ba53a](https://github.com/pacharanero/sct/commit/45ba53ac76905be0410d9b9ec24fe369d6d3266a))

### Documentation

- **roadmap**: Mark R4 (load harness + pool fix) done, split separated-run curves to R67 ([d603a34](https://github.com/pacharanero/sct/commit/d603a34bbd62ea25649eb3510fe9552f8fc99ada))

- **lib**: Add tested doctests to the public library API (R22) ([f545d3b](https://github.com/pacharanero/sct/commit/f545d3bccedee8d4f0a2f811187530fd3c7eedc2))

- **roadmap**: Remove completed items (R1/R2/R4/R10/R15/R22/R28-30), fold SAYT into R68 ([3859e35](https://github.com/pacharanero/sct/commit/3859e3574562b84385657cb2121b41de409780a8))

- **roadmap**: Migrate exploratory ideas (R48-R66) to GitHub issues (#41-#59, label: idea) ([eb9b58d](https://github.com/pacharanero/sct/commit/eb9b58d1a905e6fb8e59e6aa0f1e080a0e402127))

- Add SCT design conversation ([27f2dff](https://github.com/pacharanero/sct/commit/27f2dff6c189ed95d11f1a4fafab9d439a56a698))

- **roadmap**: Add R69 dm+d GTIN barcode -> AMPP -> BNF/ATC drug-class capability ([bcda7b6](https://github.com/pacharanero/sct/commit/bcda7b6e5fd76e2d9e65ee61da2a63ca99db406a))

### Features

- **codelist**: Add interactive concept picker ([0633576](https://github.com/pacharanero/sct/commit/06335769b051ffdfee702b849aac822b90527ddf))

- **codelist**: Import from CSV, OpenCodelists CSV, and FHIR ValueSet (R27) ([b6316b2](https://github.com/pacharanero/sct/commit/b6316b204fc6cd6bce67f587160e3e52b2e99c94))

- Add size viewer ([#39](https://github.com/pacharanero/sct/issues/39)) ([508898f](https://github.com/pacharanero/sct/commit/508898f04b7d6fcf807c1ef41f0ebf94012891e5))

### Other

- Bump to 0.18.5 ([66d5ba9](https://github.com/pacharanero/sct/commit/66d5ba9c7da6cd8d7c8613013ea62241389df9b8))

## [0.18.4] - 2026-07-10

### Performance

- **serve**: Pool warm read-only connections (~10x concurrent throughput) ([6da60cf](https://github.com/pacharanero/sct/commit/6da60cf72511ab07f03855c9c5aac50a071ff68f))

## [0.18.3] - 2026-07-10

### Bug fixes

- **mcp**: Satisfy clippy::question_mark on a newer stable toolchain ([7bb2429](https://github.com/pacharanero/sct/commit/7bb242948a5d73628da1bf19306ac20eb784b396))

- **mcp**: Avoid full-table schema_version scan on startup ([#32](https://github.com/pacharanero/sct/issues/32)) ([239bf6b](https://github.com/pacharanero/sct/commit/239bf6b3e46eab93909ac30b5c941a7563e85faf))

- **conformance**: Translate check matches any result; no-map fixture ([#30](https://github.com/pacharanero/sct/issues/30)) ([6383a43](https://github.com/pacharanero/sct/commit/6383a43c14d668027c57253917c29373256ec664))

- **map**: Match ICD-10 with dots stripped both sides, not canonicalise ([#31](https://github.com/pacharanero/sct/issues/31)) ([f16dac3](https://github.com/pacharanero/sct/commit/f16dac37979ec3f79706d1486c8f5ae66142b933))

- **cli**: Expand a leading ~/ in every path argument ([f1d5c89](https://github.com/pacharanero/sct/commit/f1d5c89f7437f947793dc20a37259534e54499a9))

- **cli**: Hide the --input alias and animate sqlite's index/FTS phase ([e6c88d9](https://github.com/pacharanero/sct/commit/e6c88d9753a87f723e459a7c9562860f6112008c))

### Build

- Include the interactive TUIs in the default build ([39d8bb9](https://github.com/pacharanero/sct/commit/39d8bb94e60c69185e3ee825e72e494f8b547cc4))

### Documentation

- Add Docker Hub deploy route, refresh benchmarks, fix CLI drift ([faf80c7](https://github.com/pacharanero/sct/commit/faf80c79c274eab4a63e52a5027ca4867a360bcb))

- **roadmap**: AEHRC editor/desktop interop + concept-history feature ([8064ee1](https://github.com/pacharanero/sct/commit/8064ee1a91d98f36856ec7f56433abbf1959926b))

- **roadmap**: Same-hardware sct serve vs Ontoserver benchmark comparator ([a2970c1](https://github.com/pacharanero/sct/commit/a2970c1732dcae640fd31c1016f0c9e60d224d14))

- **roadmap**: Note the on-box loopback run as the definitive Ontoserver bench ([0a63cd3](https://github.com/pacharanero/sct/commit/0a63cd38ea6cd93443f27b835c518b99925529b4))

- **roadmap**: Keep commercial-server comparison private; state public bench policy ([67c7cf6](https://github.com/pacharanero/sct/commit/67c7cf688f0500e251a1de807550518c6a6c08f7))

- **roadmap**: Link open issues; sharpen SAYT into a dual-use design ([a731713](https://github.com/pacharanero/sct/commit/a731713b4bbf2dff106db44f10b35dc8e3f952b0))

- **roadmap**: Stable R## identifiers, soft-wrap, consistent bullets ([55d34e9](https://github.com/pacharanero/sct/commit/55d34e95a021b6ac3ad441ee7454c7be759e2c33))

- **mcp**: Correct --embeddings help - not auto-discovered ([#34](https://github.com/pacharanero/sct/issues/34)) ([01b8df7](https://github.com/pacharanero/sct/commit/01b8df7986ee1288242dc2835665d3e4b44428f4))

- **roadmap**: Refresh open-issues snapshot (tracker now clear) ([0c9925a](https://github.com/pacharanero/sct/commit/0c9925a28b06d66db61d7965a387eddb4adcd1a8))

### Features

- **codelist**: Export --format fhir-json (FHIR R4 ValueSet) ([7c3bcdb](https://github.com/pacharanero/sct/commit/7c3bcdb6f56ef9cf015fed6c1a47ae50f532b76c))

- **bench**: Load.sh - concurrent load-testing harness for sct serve ([284330d](https://github.com/pacharanero/sct/commit/284330da29890e8300aae5ea31fd6cd4f5408d3c))

- **sayt**: Search-as-you-type over the FST index (TUI + stdio + HTTP) ([52bdf9d](https://github.com/pacharanero/sct/commit/52bdf9d134551068c3ce3f7af19b03503e6d35eb))

- **map**: Tolerate undotted ICD-10 input (I219 == I21.9) ([#31](https://github.com/pacharanero/sct/issues/31)) ([61f2948](https://github.com/pacharanero/sct/commit/61f294889d4ecd497dbeb1122d6bc557e8cf421d))

- **serve**: TerminologyCapabilities at /metadata?mode=terminology ([#35](https://github.com/pacharanero/sct/issues/35)) ([6118cd2](https://github.com/pacharanero/sct/commit/6118cd2781f65bfac0652cf3c04848140038a1cf))

- **serve**: FHIR batch Bundle at POST / ([#37](https://github.com/pacharanero/sct/issues/37)) ([6723500](https://github.com/pacharanero/sct/commit/6723500641379adb4dbe44bfa9fbed2390942a54))

- **cli**: Rename --input to --ndjson on NDJSON-consuming commands (R2) ([616f5b8](https://github.com/pacharanero/sct/commit/616f5b8ceeaf0944059a104c01419ee071368fab))

- **cli**: Live progress bars with ETA for the long-running builds (R1) ([6449697](https://github.com/pacharanero/sct/commit/6449697a762020bb57ac9f0d326e30e7e3121573))

- **ndjson**: Per-section progress bars across the RF2 load and build ([9a92da1](https://github.com/pacharanero/sct/commit/9a92da133426443db79d0cfffe62f2a030695d9c))

## [0.18.2] - 2026-07-09

### CI

- **release**: Publish a multi-arch sct image to Docker Hub on release ([d693c66](https://github.com/pacharanero/sct/commit/d693c6645a018a9edddeb810b0ebb6ab32c2305b))

### Chores

- Fix dangling doc sentence and zensical emoji extension path ([f7a839f](https://github.com/pacharanero/sct/commit/f7a839f028e801e5dbdac62d36e75855e94d05a4))

### Documentation

- **spec**: Commit to Compose + separate Caddy (Option A) in deployment plan ([9687bd8](https://github.com/pacharanero/sct/commit/9687bd860176e6eb511c67fb2e3e625f1828ffd5))

- **semantic**: Replace fabricated examples with verified output; set honest expectations ([15eb247](https://github.com/pacharanero/sct/commit/15eb247d3190344cee95598a0049fea117cfd39f))

- Note 4096-char description-length readiness in trud/ndjson ([1baae7c](https://github.com/pacharanero/sct/commit/1baae7cb119e4c1b1ab3f24afae8ede79317881f))

- **roadmap**: Remove completed items, verify claims, tidy stray note ([a71fe84](https://github.com/pacharanero/sct/commit/a71fe84a1d6935a3b9c676b39dd56415ca306850))

- **deploy**: Rewrite the self-host guide for the Caddy-fronted stack ([d921bf1](https://github.com/pacharanero/sct/commit/d921bf1d92cf7b3fa29c4dabb0eb62580c8dd878))

### Features

- **embed**: Stamp model + text scheme into Arrow metadata; verify at query time ([3654fb9](https://github.com/pacharanero/sct/commit/3654fb9a435161e7b8d674802567036591a23ef7))

- **deploy**: TLS reverse proxy for sct serve via Caddy + Compose ([0820924](https://github.com/pacharanero/sct/commit/0820924ace553e99f5f38c5f59e4d5ccdab708e9))

## [0.18.1] - 2026-07-08

### Chores

- Rename specs/ to spec/ for consistency across repos ([8169ddc](https://github.com/pacharanero/sct/commit/8169ddc35e0532a2a6843fa49049c852c347720f))

### Documentation

- **roadmap**: Add concurrent load-testing harness item for sct serve ([c603896](https://github.com/pacharanero/sct/commit/c603896fea6322d1218cd49c3461db919a0dbf67))

- **roadmap**: Note DB-wide INTEGER columns + optional one-pass build as potential ([9ce66ad](https://github.com/pacharanero/sct/commit/9ce66adfbc807b712b3da3a5dfe1ccb23179097c))

- **spec**: Add sct serve appliance deployment design ([d517943](https://github.com/pacharanero/sct/commit/d51794366d1aa679a141e95ee34c081db6052381))

### Performance

- **tct**: U64 closure + INTEGER concept_ancestors columns ([6babaa8](https://github.com/pacharanero/sct/commit/6babaa8975eb938e98971c829b913472e667e8e1))

## [0.18.0] - 2026-07-07

### CI / dependencies

- **deps**: Upgrade axum 0.7->0.8, rusqlite 0.39->0.40, sha2 0.10->0.11, toml 0.8->1.1 ([e15cd60](https://github.com/pacharanero/sct/commit/e15cd60fdcb817d0017699d26e9eda1814d83e7b))

### Performance

- **ecl**: Index-probe small refinements, bulk-build sets, buffer stdout ([3c47992](https://github.com/pacharanero/sct/commit/3c4799208dd787b1d4820978bf3842b93891ae56))

## [0.17.1] - 2026-07-07

### Bug fixes

- **build**: Make optional deps available on Windows; add Windows CI check ([a8ac793](https://github.com/pacharanero/sct/commit/a8ac7934a1bba4b6f0620aeba6a708939d948300))

## [0.17.0] - 2026-07-06

### Build

- Include sct serve in the default build ([4fd6945](https://github.com/pacharanero/sct/commit/4fd69459c99e98b9715787101618e486fea8e6a1))

### CI

- Gate FHIR conformance on every push (sct serve vs committed fixture) ([c00b390](https://github.com/pacharanero/sct/commit/c00b3901d802de7c058cec9ffce14b7daea40bfb))

### CI / dependencies

- **deps**: Bump actions/cache from 6.0.0 to 6.1.0 ([73fe86b](https://github.com/pacharanero/sct/commit/73fe86b5d855c68f11f789cdce2604fe7a8ef926))

### Chores

- **dist**: Point Scoop at shared pacharanero/scoop bucket ([eefff15](https://github.com/pacharanero/sct/commit/eefff152e328ebb7c03ce3d5dc25ee1a83cf0175))

- **s/install**: Add --serve and --dmwb feature flags, plus --help ([72121b6](https://github.com/pacharanero/sct/commit/72121b64780ab05a92c615bb78a5cb3942d8329c))

- **s/install**: Make --full mean everything and print the feature set ([ad1d82d](https://github.com/pacharanero/sct/commit/ad1d82dfe2e88855b0f2cfeb213907c880d060d6))

- Ignore all benchmark reports, not just .md ([4ec5890](https://github.com/pacharanero/sct/commit/4ec5890425adb3bb0015dbeaef37ae5df063474f))

### Documentation

- **roadmap**: De-duplicate TODO vs Distribution; update transcode/crosswalk refs to sct map ([ea820e0](https://github.com/pacharanero/sct/commit/ea820e027cedcd61f3ee4c5f754f356334c9dbf3))

- Replace ASCII data-flow diagrams with Mermaid; enable Mermaid rendering ([e164dd0](https://github.com/pacharanero/sct/commit/e164dd0db90d77013861c31bb37226377671832b))

- **roadmap**: Add externally-verified FHIR conformance (HL7 FHIR Validator) ([9569a15](https://github.com/pacharanero/sct/commit/9569a15310df3b8fb77acb6b7a35b74f886ec138))

### Other

- Merge dependabot #29: bump actions/cache 6.0.0 -> 6.1.0 ([6e87dd8](https://github.com/pacharanero/sct/commit/6e87dd8d2f24209e801f57fcdf58e5d7c840c77f))

- Add s/snowstorm-lite one-command comparator setup ([90dc954](https://github.com/pacharanero/sct/commit/90dc95488f75710ef90c6ebffdafb3492330e563))

- **conformance**: FHIR-correct fixes surfaced by testing against Ontoserver ([fb6edde](https://github.com/pacharanero/sct/commit/fb6eddee1395aef0c245965e98e24d5646df556d))

- Add readable bar-chart output; report leads with chart + code-fenced table ([e671090](https://github.com/pacharanero/sct/commit/e671090f4019dd24296695a1ea7e668517c176d1))

- Fix stale stddev (subshell bug) + de-emphasise summed total ([14f59c0](https://github.com/pacharanero/sct/commit/14f59c083b24f2ebcd3549bed22a30135269c981))

- Add --sct-fhir mode for like-for-like sct-serve-vs-FHIR comparison ([4ad2ae1](https://github.com/pacharanero/sct/commit/4ad2ae1ae8c723cb8807beabca97214b2d21fe80))

- Fix set -u crash on --write-benchmarks in --sct-fhir mode ([ba751e0](https://github.com/pacharanero/sct/commit/ba751e0b85a2541e8514a1fc20b07ba29a5d1066))

- Fill in ancestor depth in FHIR-vs-FHIR mode ([17a26ab](https://github.com/pacharanero/sct/commit/17a26ab9b3ec5fbf09eb8b5786923a9bf66e4c6e))

- Add in-process profiling harness for core query paths ([de88b52](https://github.com/pacharanero/sct/commit/de88b522c226335f1345204f0ee1265e1a843b41))

### Performance

- **ecl**: Switch IdSet to BTreeSet<u64> - 2.3x faster large expansions ([ce417d4](https://github.com/pacharanero/sct/commit/ce417d485bb02c71fc8405f982423acda128d51f))

### Refactor

- **benchmarks**: Consolidate bench/ + benches/ + benchmarks/ into one dir ([2b1b7a5](https://github.com/pacharanero/sct/commit/2b1b7a5a8af3dad928f2d0af3b87547c1f86b4d4))

## [0.16.0] - 2026-07-05

### Chores

- Release 0.16.0 ([3a467e4](https://github.com/pacharanero/sct/commit/3a467e410370a46c72f639d3830d07a8fd8720be))

### Features

- **cli**: Standardise output on --format text|json|yaml; --template for line templates **[breaking]** ([9f3f714](https://github.com/pacharanero/sct/commit/9f3f714021d73a14f4ff444c986f6c3b1f1885fa))

## [0.15.0] - 2026-07-05

### Chores

- Release 0.15.0 ([f743dc9](https://github.com/pacharanero/sct/commit/f743dc9e8fb968c0f413ed973652abc17914a9dd))

### Features

- **cli**: Unify cross-terminology mapping under 'sct map' ([464422e](https://github.com/pacharanero/sct/commit/464422e9e57c37fa100d7bf106a2c8f788512738))

## [0.14.0] - 2026-07-05

### Bug fixes

- Fix CI clippy and reuse checks ([b8bc590](https://github.com/pacharanero/sct/commit/b8bc5903cecc39ede722754fe750f9b0a639d232))

### CI / dependencies

- **deps**: Bump softprops/action-gh-release from 3.0.0 to 3.0.1 ([#27](https://github.com/pacharanero/sct/issues/27)) ([6b5b87d](https://github.com/pacharanero/sct/commit/6b5b87d35e7ac1654defa61a2c6af289d33eca04))

- **deps**: Bump actions/cache from 5.0.5 to 6.0.0 ([#26](https://github.com/pacharanero/sct/issues/26)) ([406bb56](https://github.com/pacharanero/sct/commit/406bb5607568d2d62cc98c736c172d54b09bc12f))

- **deps**: Bump actions/setup-python from 6.2.0 to 6.3.0 ([#25](https://github.com/pacharanero/sct/issues/25)) ([4452b43](https://github.com/pacharanero/sct/commit/4452b433521984811efd3911ce73128fed4b8740))

- **deps**: Bump actions/checkout from 6.0.2 to 7.0.0 ([#24](https://github.com/pacharanero/sct/issues/24)) ([fb3718b](https://github.com/pacharanero/sct/commit/fb3718b92856c272e0b2d57b850eb00d8f374c57))

### Chores

- Release 0.14.0 ([aa56e7d](https://github.com/pacharanero/sct/commit/aa56e7d9932862bf6316d192519d952f99eb22c3))

### Documentation

- Add docker terminology server quickstart ([58f6c63](https://github.com/pacharanero/sct/commit/58f6c639ea4634d7a7f89dd71886bdfe7a4e1027))

- Drop Runme/walkthrough scripts; roadmap: add AI-benchmark + prior-art ideas ([d15fcc0](https://github.com/pacharanero/sct/commit/d15fcc0511779f1df4446bde44ffa3619255c149))

### Features

- **cli**: Add completions installer ([bbea671](https://github.com/pacharanero/sct/commit/bbea671f19ef884e654ba79c4a97a56439b393f7))

- **cli**: Add sct diagram and sct ecl compress (slice 1) ([a7d34c0](https://github.com/pacharanero/sct/commit/a7d34c0af2a18c04904b430c29e766a53f7192fa))

### Other

- Add docker compose terminology server ([439ab63](https://github.com/pacharanero/sct/commit/439ab6318238e186b1301bcb61800b849a8ba38c))

- Improve docs server port selection ([9cd505f](https://github.com/pacharanero/sct/commit/9cd505f8a7045f2d870c17478139e2af2cbb67fe))

- Add FHIR conformance benchmark harness ([e8c8244](https://github.com/pacharanero/sct/commit/e8c82446c77e88fd7e0ee2ccefb184e183d9ede8))

- Clarify DMWB Read v2 import status ([8082dee](https://github.com/pacharanero/sct/commit/8082dee2f6c7a7779da7da861e9fbf9cb53853fb))

- Import Read v2 item 9 maps ([ac3b0a5](https://github.com/pacharanero/sct/commit/ac3b0a5d093895471bea8cb1c9c55afc05608302))

- Bump version to 0.13.0 ([75f419b](https://github.com/pacharanero/sct/commit/75f419bca45b80cc0ec078065329aa8bef7db569))

- Switch Homebrew releases to shared tap ([8ddfa5a](https://github.com/pacharanero/sct/commit/8ddfa5aa394d6678d1c7b3b2bc37be73f5dac026))

- Update roadmap after multi-terminology work ([540ad57](https://github.com/pacharanero/sct/commit/540ad574d52a45d9602fdbb61b5d8213579563de))

- Allow minor and major version bumps ([b005255](https://github.com/pacharanero/sct/commit/b005255a761ef5b1e51cd560db8f3029a26ba808))

- Add ICD support roadmap notes ([03305ed](https://github.com/pacharanero/sct/commit/03305ed6599ba76fbe6c9ca98f8b66567b33eba8))

- Merge pull request #28 from pacharanero/codex/completions-install ([4d563d8](https://github.com/pacharanero/sct/commit/4d563d84ad4ba4a26a41586455f8998464d85258))

- Bump arrow and parquet to remove thrift ([f61c5e7](https://github.com/pacharanero/sct/commit/f61c5e7239238623177bd3cb9716309033b98061))

- Document trud subscription summary ([9830c24](https://github.com/pacharanero/sct/commit/9830c2441b35c118b89533f834dc23c2b8f5157e))

## [0.12.0] - 2026-06-24

### Documentation

- Add DMWB walkthrough ([3f0f492](https://github.com/pacharanero/sct/commit/3f0f492e8ee2e3e790b9a3c531c12d038158b5ad))

- Update roadmap status ([8cbd11a](https://github.com/pacharanero/sct/commit/8cbd11a559aba5c01a204066615e621f3fb81514))

- Document Read v2 item 9 source ([a448180](https://github.com/pacharanero/sct/commit/a448180cf0fa2cacec6847f583b922a40b6173e7))

### Other

- Generalise crossmap storage ([9a7946a](https://github.com/pacharanero/sct/commit/9a7946a0289947c59b2136e6c25199048ae93961))

- Tidy specs layout ([56af08d](https://github.com/pacharanero/sct/commit/56af08dc5afb0b7022775b0d784a4cedfdc0d3b9))

- Bump version to 0.12.0 ([e8b60d7](https://github.com/pacharanero/sct/commit/e8b60d792074e5cb60c9a03af063036f1c44377c))

## [0.11.0] - 2026-06-22

### Chores

- Release 0.11.0 - trud --pipeline honours ndjson shaping flags ([48c24a3](https://github.com/pacharanero/sct/commit/48c24a34390a8161ffbb0d280e6ee6ca0a27948b))

### Features

- **trud**: Pipeline --include-inactive, --refsets and --locale into ndjson ([e4d4b89](https://github.com/pacharanero/sct/commit/e4d4b899745a01731e379e6d83303a857223660c))

## [0.10.1] - 2026-06-22

### Bug fixes

- **ndjson**: Make --include-inactive actually include inactive concepts ([4786599](https://github.com/pacharanero/sct/commit/47865996ed8996399ed966045f57dfc228e8b17b))

### Chores

- Release 0.10.1 - fix --include-inactive no-op ([49f3a68](https://github.com/pacharanero/sct/commit/49f3a68eff480ea3f6c671dc6c8899c743e042bd))

## [0.10.0] - 2026-06-12

### Chores

- Release 0.10.0 - cross-terminology mapping (DMWB-replacement core) ([ac4df8f](https://github.com/pacharanero/sct/commit/ac4df8fab188274616c72ce54911361621968116))

### Documentation

- **spec**: Cross-terminology mapping + DMWB replacement design ([d40e711](https://github.com/pacharanero/sct/commit/d40e7118a05e9a3de921ad3b0fda36b3646a7b54))

### Features

- **maps**: RF2-native SNOMED CT -> ICD-10 / OPCS-4 crossmaps (Phase 1a) ([b45cf0d](https://github.com/pacharanero/sct/commit/b45cf0dd65f13e58868ef02b709dd9713c9e8398))

- **maps**: RF2-native concept history / inactive forwarding (Phase 1b) ([625b335](https://github.com/pacharanero/sct/commit/625b3355806bc30a6294af898c8dd322c2a85ba6))

- **transcode**: Sct transcode - cross-terminology code mapping (Phase 2) ([f89fd81](https://github.com/pacharanero/sct/commit/f89fd81dcf1f1aa6cfdc7583a110b3468bd598cf))

- **crosswalk**: Sct crosswalk - all equivalents of a code (Phase 2 complete) ([b080409](https://github.com/pacharanero/sct/commit/b080409b7a5cc046ca44877ac93d9b2afe5c5d7b))

- **serve**: ConceptMap/$translate over the crossmaps (Phase 4) ([5737b31](https://github.com/pacharanero/sct/commit/5737b31a9ad488f100389b6be6a01987edcd4f8e))

- **codelist**: Cross-terminology export incl. ICD-10/OPCS-4 (Phase 5) ([e98135a](https://github.com/pacharanero/sct/commit/e98135af5c7520acddff1eb91898b485c390b9b6))

- **dmwb**: DMWB .mdb introspection via jetdb; Read v2 import gate fails (Phase 3) ([2d0f060](https://github.com/pacharanero/sct/commit/2d0f060caf4e77668086b1d6fc1a1921a2632a12))

## [0.9.3] - 2026-06-08

### Chores

- Sync Cargo.lock to 0.9.2 ([e988f77](https://github.com/pacharanero/sct/commit/e988f77f6ccf416dd7e908a0892a8e7683840bf0))

- REUSE-compliant SPDX headers across the repo ([4b30f2e](https://github.com/pacharanero/sct/commit/4b30f2ee34c0b86bf1518164331864c2d61e29fb))

- Release 0.9.3 (AGPL crate publish + SPDX headers) ([be877e8](https://github.com/pacharanero/sct/commit/be877e8eaa09949379ed7db53bcddf107ebd23aa))

## [0.9.2] - 2026-06-08

### Chores

- License under AGPL-3.0-or-later (match LICENSE and README) ([cd363d2](https://github.com/pacharanero/sct/commit/cd363d2f36a97a0b48f183cfa562e83fe0dd6254))

## [0.9.1] - 2026-06-08

### Build

- **release**: Produce .deb, .rpm, .dmg, and bare .exe artifacts ([7584ef4](https://github.com/pacharanero/sct/commit/7584ef49db59b2dfabbdf639d40e7633e8187c04))

### Documentation

- Rich content-tabs install section; enable pymdownx.tabbed ([097169b](https://github.com/pacharanero/sct/commit/097169b826122b7c426ba1bc8aab988d2e41e8d7))

## [0.9.0] - 2026-06-07

### Features

- **serve**: Serve .codelist files as stored FHIR ValueSets ([2bb2b8a](https://github.com/pacharanero/sct/commit/2bb2b8a897d5783d7f21c5be8c19ea7509950b14))

## [0.8.0] - 2026-06-07

### Chores

- Drop tracked .downloads/ placeholder; fix stale doc path ([062581d](https://github.com/pacharanero/sct/commit/062581de88f774aa2b7df337d59ea535cfd4863e))

### Features

- **codelist**: Composable codelists via `includes:` ([e8a46c7](https://github.com/pacharanero/sct/commit/e8a46c760a58b916cef4328071de29dff2593485))

## [0.7.2] - 2026-06-04

### Performance

- **serve**: SQL fast path for single-operator $expand ([887d99d](https://github.com/pacharanero/sct/commit/887d99d5b7af0ad98ef4adc34a2de7728c06bf01))

## [0.7.1] - 2026-06-04

### Performance

- **ecl**: Use the transitive-closure table for <</>>; warn when absent ([bd9628f](https://github.com/pacharanero/sct/commit/bd9628fef46ca8c4f2b592dd82e7622313d4c0ad))

## [0.7.0] - 2026-06-04

### Documentation

- Prune completed items from roadmap; document schema v4 in ndjson docs ([fa4a06c](https://github.com/pacharanero/sct/commit/fa4a06c988de40468fa7a076168631323a346f73))

### Features

- **serve**: FHIR R4 terminology server (Phase 1) ([7b157c1](https://github.com/pacharanero/sct/commit/7b157c16cdc99d6e48e4de5f68d285e9bfdad85f))

### Tests

- Add synthetic licence-free RF2 fixture + full-pipeline end-to-end tests ([d53724b](https://github.com/pacharanero/sct/commit/d53724b7448dbd0d9bcca5b6377a8d33aab990c8))

## [0.6.2] - 2026-06-04

### Documentation

- Add "Why code lists?" page; split "Why Build This?" nav section ([2ad064d](https://github.com/pacharanero/sct/commit/2ad064d112c527138015f865cdbdc7c1042cbfaf))

- Cite the QRISK2 code-selection incident as numbered references ([c206dec](https://github.com/pacharanero/sct/commit/c206dec01ce1ded181aa3e3ba8e1b6eb8f7f941f))

- Move the "why" pages into a docs/why/ folder ([fdaa12b](https://github.com/pacharanero/sct/commit/fdaa12b14d15881ebae5185a912d4aa2db69735e))

- **nav**: Group commands into task-based top-level sections ([f339472](https://github.com/pacharanero/sct/commit/f33947219a1eac15dadff1d1e3df55577fff28b4))

### Other

- Removed every last bastard emdash ([7cb9a88](https://github.com/pacharanero/sct/commit/7cb9a886733a6c24563a2068c18fa1cb2fcc39c6))

### Refactor

- **codelist**: Drop the unimplemented `publish` command (Q7) ([3ff5ce7](https://github.com/pacharanero/sct/commit/3ff5ce7c4c1f0fe3f6117785a0449f0119052393))

## [0.6.1] - 2026-06-04

### Features

- Add --ids (pipe-friendly) mode to read-side commands ([01b32a5](https://github.com/pacharanero/sct/commit/01b32a595703d4a7e12ecad0bc1ead62c3a32c8a))

## [0.6.0] - 2026-06-04

### Features

- **ecl**: Add composable `sct ecl expand` + stdin for `codelist add` ([712663b](https://github.com/pacharanero/sct/commit/712663bca691818d5e56031ecc41872cb9ed977b))

## [0.5.2] - 2026-06-04

### Bug fixes

- **ndjson**: Make --locale dialect-aware via language reference set id ([37f118f](https://github.com/pacharanero/sct/commit/37f118f0e1ef8cc4add46105260e1c6127007173))

## [0.5.1] - 2026-06-04

### Documentation

- **roadmap**: Add composable codelists idea ([628d5eb](https://github.com/pacharanero/sct/commit/628d5eb35b346a3f83c7b2f6a507be8c7f41e367))

- **roadmap**: Add interactive search-as-you-type mode ([67a9d93](https://github.com/pacharanero/sct/commit/67a9d9341ebd003fffbd056bb16e86bd95c14faf))

- Project review tidy-up (roadmap, docs, specs, coverage) ([230e3af](https://github.com/pacharanero/sct/commit/230e3af9cfc1cc308c358ebf0a3c0dc763ad21d0))

## [0.5.0] - 2026-06-03

### Features

- **ecl**: ECL parser + evaluator, wired into `codelist add --ecl` ([76c89f0](https://github.com/pacharanero/sct/commit/76c89f0f350e47a0ee6b3b5ad5d55e4d8f2eca06))

## [0.4.1] - 2026-06-03

### Performance

- **fst**: Delta-varint posting lists + optional display side-tables ([f096571](https://github.com/pacharanero/sct/commit/f096571623c4ce1915cd0e127df060aff3e4c271))

## [0.4.0] - 2026-06-03

### CI

- Auto-tag on Cargo.toml version bump ([732390e](https://github.com/pacharanero/sct/commit/732390ea814e810d7a9bd7fcb09f4da38c6af825))

- Pin GitHub Actions to SHA hashes with version comments ([ff275a1](https://github.com/pacharanero/sct/commit/ff275a1ce9b1fd0887790fbc0679265893212619))

### CI / dependencies

- **deps**: Bump rustls-webpki in the cargo group across 1 directory ([#17](https://github.com/pacharanero/sct/issues/17)) ([8403eb9](https://github.com/pacharanero/sct/commit/8403eb9ef9522acb71e58148db7c40a28cdca18d))

- **deps**: Bump rand from 0.8.5 to 0.8.6 ([6563321](https://github.com/pacharanero/sct/commit/6563321f9d4f9880d3945087dede9977fad7a056))

### Documentation

- Open zensical server in browser by default ([6a7ff0e](https://github.com/pacharanero/sct/commit/6a7ff0ecbc8c167e012b6b3d22511dacfd2d2311))

- Add documentation for SNOMED CT's GPS and IPS releases ([936bcb3](https://github.com/pacharanero/sct/commit/936bcb3cdae268de42aa7fe8456422df938bfffb))

- Add repository URL and name to mkdocs configuration ([02a7415](https://github.com/pacharanero/sct/commit/02a7415a1ca3b847c76d1cc465be4009e51ee025))

### Features

- Add specification for `sct static` command to generate static FHIR terminology service ([06a1a69](https://github.com/pacharanero/sct/commit/06a1a691db6dfd8992b6d8537ac1720b16feff7d))

- Add experimental FST-backed lexical index (sct fst) ([b2bcbbc](https://github.com/pacharanero/sct/commit/b2bcbbc7a16cfde6f49b880789f171bc977725ea))

### Other

- Tweaks to trud.md - closes #18 ([927bccb](https://github.com/pacharanero/sct/commit/927bccbd3781dc926b1be52d084b19002a38daed))

### Refactor

- Streamline test functions and introduce env-mutation lock for isolation ([350b631](https://github.com/pacharanero/sct/commit/350b6317a33a4e71bde8981bf1953afcffd46de2))

## [0.3.11] - 2026-05-20

### CI / dependencies

- **deps**: Bump actions/upload-pages-artifact from 4 to 5 ([#13](https://github.com/pacharanero/sct/issues/13)) ([6ba2699](https://github.com/pacharanero/sct/commit/6ba269921884e999aa469b9c84acffa14481661d))

- **deps**: Bump actions/upload-artifact from 7.0.0 to 7.0.1 ([#14](https://github.com/pacharanero/sct/issues/14)) ([0217354](https://github.com/pacharanero/sct/commit/0217354a5d6d8e26d41baec717380852434cdf5f))

- **deps**: Bump softprops/action-gh-release from 2.6.1 to 3.0.0 ([#15](https://github.com/pacharanero/sct/issues/15)) ([ab0b945](https://github.com/pacharanero/sct/commit/ab0b945beb6aa5d7d1109f7155fe9ce84936a18a))

- **deps**: Bump actions/cache from 5.0.4 to 5.0.5 ([#16](https://github.com/pacharanero/sct/issues/16)) ([b4f496d](https://github.com/pacharanero/sct/commit/b4f496db9b44ca3e7074b6d0ebb6e2388d8bdaef))

### Documentation

- Link walkthrough installation to README instead of duplicating ([d73063b](https://github.com/pacharanero/sct/commit/d73063b6b8f8ef6742a16f5620b7c3372f56e8c3))

### Other

- Replace unmaintained serde_yml with serde_yaml_ng; bump ratatui to 0.30 ([b3252a5](https://github.com/pacharanero/sct/commit/b3252a5ee2b5466192822191dfd094d7b659cf04))

- Capture source release in NDJSON header and SQLite metadata table ([888d639](https://github.com/pacharanero/sct/commit/888d63944a3862f1e4cb51415e5aa510e23bc586))

- Surface in lookup, lexical, and refset with --provenance flag ([f8d17d9](https://github.com/pacharanero/sct/commit/f8d17d9f8cd30572b8dc6b2050a926c770663a1d))

- Extend to embed/semantic, mcp, and codelist auto-population ([ff43cfd](https://github.com/pacharanero/sct/commit/ff43cfd7222e04899888033586586ca7323cf4c8))

- --include-maps adds crosswalk columns on export ([e105ca3](https://github.com/pacharanero/sct/commit/e105ca3fd7ca038dc298a6a69ebe48558352020b))

- Sketch exploration/data-science surfaces ([985b2b4](https://github.com/pacharanero/sct/commit/985b2b4b2138022d307bf2df24a58afe9921e3d8))

- Add first MMR vaccination procedures codelist ([0ffc98e](https://github.com/pacharanero/sct/commit/0ffc98e2ee18f634928104ccae3ccc15fac287d3))

- Unify db/embeddings/config discovery across all commands ([96f5dce](https://github.com/pacharanero/sct/commit/96f5dce7ae7b535a09b9cb3ee8b7b56acc659c56))

## [0.3.10] - 2026-04-11

### Bug fixes

- Exit cleanly on SIGPIPE instead of panicking ([2d47d05](https://github.com/pacharanero/sct/commit/2d47d050c9ec999c3c5207a0bc5ad03c761d0dd7))

- Clear clippy --all-targets warnings in trud.rs ([5922eba](https://github.com/pacharanero/sct/commit/5922ebaa14aaa8231c13537c9e74d686656b3d80))

### Chores

- Add pre-commit hook running fmt + clippy ([d65b417](https://github.com/pacharanero/sct/commit/d65b417d29fa17018b36113cdac5f67d35f3fa34))

### Documentation

- **roadmap**: Document --refsets all as a future job ([8b8768b](https://github.com/pacharanero/sct/commit/8b8768bb26af1f30fb7b1e8b511ac06bc20e536f))

- Split walkthrough into focused pages and add refset section ([f17e1b4](https://github.com/pacharanero/sct/commit/f17e1b4d20e230f2fd6ebc14ffb00e9a60d0ce6b))

- Remove old monolithic walkthrough.md ([d03d362](https://github.com/pacharanero/sct/commit/d03d362c99b55c907a95a7335fd8b067af32970e))

- Update README ([3d99cda](https://github.com/pacharanero/sct/commit/3d99cda556518bc16f7f98904995d0bab8c12ab4))

### Features

- Add Simple refset support end-to-end ([76e6f0f](https://github.com/pacharanero/sct/commit/76e6f0ffa3b1c407976bf2c348842daa0c966b3b))

- Configurable one-line concept listing format ([95fe2d2](https://github.com/pacharanero/sct/commit/95fe2d28c9151fa1fc4bc55ce11b49347d3a98d1))

- Update installation instructions and add shell one-liners for easier setup ([894bbaa](https://github.com/pacharanero/sct/commit/894bbaa4841eaf180c55a6f96b4a05745064840a))

### Other

- Add install.ps1 and auto-bump Homebrew tap + Scoop bucket on release

Tier 2 distribution wiring. Each release now fans out to package managers
automatically, on top of the Tier 1 GitHub Releases + crates.io + curl|sh
flow already in place.

install.ps1: Windows PowerShell installer, the counterpart to install.sh.
Auto-detects architecture, looks up the latest release tag via the GitHub
API, downloads sct-windows-x86_64.zip plus SHA256SUMS, verifies the
checksum, extracts to $env:LOCALAPPDATA\sct\bin by default (overridable
via $env:SCT_INSTALL_DIR), and offers to add the install directory to
the user PATH.

  # One-liner install on Windows:
  iwr -useb https://raw.githubusercontent.com/pacharanero/sct/main/install.ps1 | iex

release.yml: new `update-taps` job that runs after the GitHub release is
published. It pulls the just-published SHA256SUMS, extracts each of the
five per-target hashes, and rewrites:

  - Formula/sct.rb          in pacharanero/homebrew-sct
  - bucket/sct.json         in pacharanero/scoop-sct

then commits and pushes. Both target repos are cloned with a PAT stored
as the TAP_REPOS_TOKEN secret — this must be a token with write access
to both repos. Without the secret, the job will fail visibly but the
main release (GitHub Release + crates.io) will still succeed, since
update-taps has `needs: release` and is not itself a prerequisite for
anything downstream.

The Scoop manifest also carries its own `checkver` / `autoupdate` block,
so Scoop's own update machinery can pick up new versions without this
workflow — the workflow just makes the update immediate rather than
eventually-consistent.

Roadmap: marked the distribution checklist items complete and added a
"Future distribution work" sub-list for the harder items (macOS
notarization, Windows Authenticode signing, .deb/.rpm, winget, nixpkgs)
that still need either money or patience.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com> ([9ad8771](https://github.com/pacharanero/sct/commit/9ad8771a5bf0915b3fae2ab8e0e3b48c5bedac07))

- Removed old, completed work from spec.md ([6589b6b](https://github.com/pacharanero/sct/commit/6589b6b33b24462bad29865ec57b051ad3f3fbf5))

- Clarify cargo-binstall is a separate plugin ([de2eec8](https://github.com/pacharanero/sct/commit/de2eec8bb31b325907a746fe9fc0686b2864dc62))

- Bump version to 0.3.10 ([ccc12a1](https://github.com/pacharanero/sct/commit/ccc12a1d59b80e422059ecbcfec82dc8dde533b5))

### Refactor

- Unify concept-list output via format module + shared open_db ([922ac4b](https://github.com/pacharanero/sct/commit/922ac4b455d23cff7eb59d5efe94f6141f66eb56))

## [0.3.9] - 2026-04-10

### Bug fixes

- Update path to Cargo.toml and adjust git add command ([c6f2cc0](https://github.com/pacharanero/sct/commit/c6f2cc0a417816d3409f2f0d343d09e545a01748))

- Update readme path in Cargo.toml ([01efae6](https://github.com/pacharanero/sct/commit/01efae6c34200fc181a004409c90ff68a15455a9))

### Other

- Add Windows + Linux ARM builds, SHA-256 checksums, and curl|sh installer

Extends the release workflow's matrix to build five targets on tag push:
  - x86_64-unknown-linux-musl   → sct-linux-x86_64.tar.gz
  - aarch64-unknown-linux-musl  → sct-linux-aarch64.tar.gz   (new, native
                                   ubuntu-24.04-arm runner, no cross-compile)
  - aarch64-apple-darwin        → sct-macos-aarch64.tar.gz
  - x86_64-apple-darwin         → sct-macos-x86_64.tar.gz
  - x86_64-pc-windows-msvc      → sct-windows-x86_64.zip     (new, zipped
                                   via PowerShell Compress-Archive)

The release job now generates a single SHA256SUMS file covering every
artefact and attaches it to the GitHub release alongside the tarballs.

install.sh is a POSIX-sh installer that users can pipe from curl:

  curl -fsSL https://raw.githubusercontent.com/pacharanero/sct/main/install.sh | sh

It auto-detects OS and architecture, fetches the latest release tag, downloads
the matching tarball plus SHA256SUMS, verifies the checksum before install,
and drops the binary at $HOME/.local/bin (override via $SCT_INSTALL_DIR).
Falls back between curl/wget and sha256sum/shasum.

Cargo.toml grows a [package.metadata.binstall] block so `cargo binstall
sct-rs` can download the prebuilt artefacts instead of compiling from source.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com> ([b79ba76](https://github.com/pacharanero/sct/commit/b79ba76ffc4a4178a602d9ed434c2b3832a1b97c))

- Bump version to 0.3.9 ([cb73f57](https://github.com/pacharanero/sct/commit/cb73f57765d0f85360ba450cd0b0c55a99fbcbf1))

### Refactor

- Integration tests for RF2 parsing and record building ([da03bfc](https://github.com/pacharanero/sct/commit/da03bfc067c4126598fca1f56b09b74468038f01))

### Styling

- Cargo fmt ([40d3d9e](https://github.com/pacharanero/sct/commit/40d3d9e4d890d7e86a53e9131b6b20e9a79853f2))

## [0.3.8] - 2026-04-10

### Bug fixes

- Fix install path in s/install ([519cf38](https://github.com/pacharanero/sct/commit/519cf38d90af598ef3e3c776de0b73ee3e6ed31e))

- Fix bug in SQL code used for demo ([4c8db51](https://github.com/pacharanero/sct/commit/4c8db51dc0d1bb8747a0e0d299296ecd83073d4f))

- Fixes to benchmarking scripts ([e3a78f1](https://github.com/pacharanero/sct/commit/e3a78f13ce47014e7f624174755554386d6a1611))

### Other

- Moves the Rust package to the repo root for simplicty ([d2aa618](https://github.com/pacharanero/sct/commit/d2aa6183e4299127a11e7c0d2beadab665e58aba))

- Extensive reqvie and update of docs ([e2755b1](https://github.com/pacharanero/sct/commit/e2755b12897bc3c8d35b8265a6fd00f998d2294c))

- Add SNOMED CT directories to .gitignore ([ed35d05](https://github.com/pacharanero/sct/commit/ed35d059808ef58404ae118235d010f2f110374d))

- Update mkdocs.yml to enhance navigation and add code copy feature ([e9db6e6](https://github.com/pacharanero/sct/commit/e9db6e6462ec3dd551fb81213061c0881a836bad))

- Update README.md for improved formatting and add trademark information ([cd248e0](https://github.com/pacharanero/sct/commit/cd248e00c348791ebcd6dc45e54c50f6b6c3876d))

- Remove video for now ([401bfb8](https://github.com/pacharanero/sct/commit/401bfb880c34e61f24b0def357a414f52075bcbf))

- Semantic search ([ef45de5](https://github.com/pacharanero/sct/commit/ef45de58a21f7db7331d548bda0c9a0b9ec3d3e5))

- Update documentation and improve SQL query examples across multiple files ([4866682](https://github.com/pacharanero/sct/commit/48666827e90dd8f3dc57fbe41958580db686e1f3))

- Walkthrough additions ([4fc60c4](https://github.com/pacharanero/sct/commit/4fc60c4d17d306ead54049e147dfd0f5bc973414))

- Specced out the next few roadmap items ([eba36ab](https://github.com/pacharanero/sct/commit/eba36ab7f89563d3aa4b6edb90f3d22054abb9b5))

- Initial tests, done in a weird way. a better way is incoming ([a24a866](https://github.com/pacharanero/sct/commit/a24a866b011e37ddcf0eb2afa6d06b20777589d7))

- Adds Transitive Closure Table feature which optimises some queries (by a small amount) ([1a0c8e4](https://github.com/pacharanero/sct/commit/1a0c8e43924ce50a18c16553dfdaad7c92abd2e9))

- Adds improved docs for Transitive Closure Tables, and some specs for new planned features ([3aa23bd](https://github.com/pacharanero/sct/commit/3aa23bdf38dbb118922af982a1c032cc29281da0))

- Devcontainer ([2bdb3fe](https://github.com/pacharanero/sct/commit/2bdb3fedaa32b2eabe938b3b93201b78a8014d52))

- Update DuckDB installation to version 1.5.1 ([38299b1](https://github.com/pacharanero/sct/commit/38299b1bd901216c112668c27ac153bedf0ef344))

- Refactor Dockerfile for better layer mgmt ([6d08674](https://github.com/pacharanero/sct/commit/6d08674fac560b377d4483bb9291acb86802b76a))

- Add jq, grep & ripgrep ([55ecda2](https://github.com/pacharanero/sct/commit/55ecda2cad10408e521afd74aff00f54a4129f63))

- Add development section to README with devcontainer setup instructions ([d5af93a](https://github.com/pacharanero/sct/commit/d5af93a70d3e84ad88d5d66a99e10079390a6147))

- Adds python3 and ollama ([2136971](https://github.com/pacharanero/sct/commit/21369715960d59672ba42aff52ed021d19584d5a))

- Merge pull request #11 from jonnyry/main

Devcontainer ([1f00cd1](https://github.com/pacharanero/sct/commit/1f00cd100d54c012322288d983711dd232cebf8f))

- Add FUNDING.yml to support GitHub Sponsors ([df49e39](https://github.com/pacharanero/sct/commit/df49e3926fbd37c859ae037b98b29237f64817dd))

- Fix inaccurate description of Hermes

Hermes is a library first, not a server — the HTTP and MCP interfaces
are optional wrappers. It can be embedded in-process with no network
overhead. It runs from source code or via Homebrew, not only as a JAR.
LMDB is BSD-licensed, not proprietary. Acknowledge the trade-offs: no
SQLite ad-hoc queryability, JVM startup cost — but note the runtime
performance. ([d64d951](https://github.com/pacharanero/sct/commit/d64d9511943b036835a6fa46aa81909e60418e95))

- Add example of installing UK monolith edition ([37724df](https://github.com/pacharanero/sct/commit/37724df82cd4d0f79f6a5796ebe2dc52cd59c5a3))

- Note Clojure as a potential barrier to contributions ([24f2cd3](https://github.com/pacharanero/sct/commit/24f2cd3a278afa87329f9ce2596b9ddf76f37719))

- Update why-build-this.md ([371550d](https://github.com/pacharanero/sct/commit/371550db341b6423f89006ce140741a171bba6a4))

- Merge pull request #12 from wardle/fix/hermes-description

Fix inaccurate description of Hermes ([bdbdfec](https://github.com/pacharanero/sct/commit/bdbdfec0655797a437aed10a778a95899e5dd6e8))

- Merge remote-tracking branch 'origin/main' ([e138723](https://github.com/pacharanero/sct/commit/e1387230bf7dd6ba8a8a8f5f9a0f60814a4a8cb1))

- TRUD-automation ([#9](https://github.com/pacharanero/sct/issues/9)) ([db6181a](https://github.com/pacharanero/sct/commit/db6181a9c9fbbfcaf786d1a105ee4a055eb6dc66))

- Sct trud check: verify local file SHA-256 against TRUD metadata

Previously `sct trud check` only checked whether a file with the expected
name existed in the releases directory — a corrupt or half-downloaded
local file would be reported as "up to date". Now, when the file is
present, its SHA-256 is re-computed and compared against the TRUD
metadata. On match, the verification is stated explicitly in the output.
On mismatch, the check exits 2 (same as "new release available") so a
`check && download` shell loop will heal the corruption automatically.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com> ([df7bcf2](https://github.com/pacharanero/sct/commit/df7bcf2108405927d5d7ca5c03ce3c3c97d52bc4))

- Minor tweaks to ETHICS.md ([386e158](https://github.com/pacharanero/sct/commit/386e1588e068f1828be4be367d66c7d87cc8b909))

- Split src into lib + bin so integration tests can live under tests/

Adds src/lib.rs that re-exports the existing modules (builder, commands,
rf2, schema) as pub, and strips the matching `mod` declarations from
src/main.rs. The binary now depends on the library via `use sct_rs::...`,
enabling integration tests under tests/ and downstream reuse, without
changing the visibility or semantics of any item inside the modules.

This is pass 1 of a two-pass refactor; pass 2 will migrate the tests
that exercise public/CLI behaviour into tests/ as integration tests
while leaving private-function unit tests in their #[cfg(test)] modules.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com> ([100c36c](https://github.com/pacharanero/sct/commit/100c36cc0da62c89822acf27d00c8aa031ec72ec))

- Bump version to 0.3.8 ([c4ec73d](https://github.com/pacharanero/sct/commit/c4ec73dd4a47a2f6f85023f5477d0531da26ff7d))

## [0.3.7] - 2026-04-02

### Other

- Add `sct lookup` command for direct SCTID and CTV3 code lookup

New CLI command that accepts a bare SCTID (numeric) to retrieve full
concept details, or a CTV3 code to reverse-lookup mapped SNOMED concepts
via the concept_maps table. Includes human-readable and --json output.

https://claude.ai/code/session_01NtVedfRo5Jpdh5TJ2dzxjE ([3db1f83](https://github.com/pacharanero/sct/commit/3db1f8319371605116fe29e13cce7ccadf9c3d98))

- Fix formatting in lookup command ([bee7455](https://github.com/pacharanero/sct/commit/bee74557707f363d1b595f84063b3bef84db3bd1))

- Merge pull request #8 from pacharanero/claude/add-snomed-lookup-eJU9D

Add `sct lookup` command for direct SCTID and CTV3 code lookup ([698b774](https://github.com/pacharanero/sct/commit/698b774caf13e74410e49ced640dd881ee4bc00a))

- Add sct serve FHIR R4 terminology server spec and roadmap ([ffb1ba2](https://github.com/pacharanero/sct/commit/ffb1ba2b36bb63a387f5e47557decc014ba37aba))

- Merge pull request #7 from pacharanero/claude/fhir-terminology-server-spec-TpT8x

spec: add sct serve FHIR R4 terminology server spec and roadmap ([c58f090](https://github.com/pacharanero/sct/commit/c58f0900afb025bc71cd09102be59d7430b971cf))

- Bump version to 0.3.7 ([e20d2d7](https://github.com/pacharanero/sct/commit/e20d2d7589d1fcb723456b5d5b12aca5071d5763))

## [0.3.5] - 2026-03-31

### Other

- Adds a Remotion video walkthrough ([13d5d56](https://github.com/pacharanero/sct/commit/13d5d56f0d8b79b0983993bb4e2d1bd0005d6acd))

- MCP gets some codelist tools ([046ddbf](https://github.com/pacharanero/sct/commit/046ddbf097489f8e472e4113f7ed89f8bb2a505c))

- Rename the crate name to sct-rs because sct is taken. Binary and usage stays the same. ([1e8a8c0](https://github.com/pacharanero/sct/commit/1e8a8c05d5a5eb18fd3a905f0d12c0a55a2e5ea6))

- Fmt ([174c81c](https://github.com/pacharanero/sct/commit/174c81c4c0d94a820a9432edf1e9b64c93781152))

- Linter appeasement ([a21ca99](https://github.com/pacharanero/sct/commit/a21ca99f6937664ca477aed4112a8c099c1e7032))

- Bump version to 0.3.5 ([a3e3562](https://github.com/pacharanero/sct/commit/a3e3562fa55c88d15f95047fa2149a68bc732d6b))

### Refactor

- Refactor and tidy of docs/specs ([bad1565](https://github.com/pacharanero/sct/commit/bad156551504e22e1188cfabfc647bbce349b645))

## [0.3.4] - 2026-03-31

### Other

- Add feature selection to install script for customizable cargo installation ([241bd83](https://github.com/pacharanero/sct/commit/241bd8354a3536e25680ccd9e8143aa61e247ab3))

- Improved documentation ([58f420a](https://github.com/pacharanero/sct/commit/58f420a36fb93ee2e7fbb1fb847d4afe637ddf08))

- Addition of codelists feature and improved documentation ([23cf791](https://github.com/pacharanero/sct/commit/23cf791fcbd6db0cd913c6609505f067d02ac052))

- Bump version to 0.3.4 ([211fb11](https://github.com/pacharanero/sct/commit/211fb11bebd0d7bbdd2b856d0c6200021479234a))

## [0.3.3] - 2026-03-30

### Chores

- Update Cargo.lock after dependency resolution ([f902350](https://github.com/pacharanero/sct/commit/f902350f9ef01db4a7e50f607f4788252239f9c0))

### Features

- **gui**: Add D3.js neighbourhood graph visualisation ([44f6f7e](https://github.com/pacharanero/sct/commit/44f6f7e93b1f98cf05ac179136b182cb13612c3d))

### Other

- Merge remote-tracking branch 'origin/claude/snomed-ct-graph-visualization-kVr5V' ([4348788](https://github.com/pacharanero/sct/commit/4348788f293d7a7d4ee87103d74198531c107460))

- Bump version to 0.3.3 ([9e30e5e](https://github.com/pacharanero/sct/commit/9e30e5ef4c5f8d8e87dacd7b5d8cec0b9cd2ea04))

## [0.3.2] - 2026-03-30

### Features

- CTV3 and Read v2 cross-map support from UK RF2 release files ([4c06635](https://github.com/pacharanero/sct/commit/4c066351d1512b2baaaaa95648e408fcce90aa11))

### Other

- Merge remote-tracking branch 'origin/claude/ctv3-snomed-mappings-vTrKY' ([34dd0bd](https://github.com/pacharanero/sct/commit/34dd0bddeac2e2d05e976989ccd710e1ad79c611))

- Adds CTV3 cross mapping capability and improved docs ([a9ea59a](https://github.com/pacharanero/sct/commit/a9ea59a4ebbee3f259c3b8e26c08cf33eebcab01))

- Bump version to 0.3.2 ([ac28de4](https://github.com/pacharanero/sct/commit/ac28de4bf5017614e283283535c487e5bce24818))

## [0.3.1] - 2026-03-30

### Chores

- Add CODE-OF-CONDUCT.md, CONTRIBUTING.md, and ETHICS.md files ([bfb1db6](https://github.com/pacharanero/sct/commit/bfb1db634c37ca513d616eadedca45dfa857058f))

### Features

- Set up GitHub Pages deployment and add Zola configuration ([681ebc7](https://github.com/pacharanero/sct/commit/681ebc755003a9f22e71e56167383830b5f09f76))

### Other

- Add docs/walkthrough.md feature tour and maintenance policy

- docs/walkthrough.md: 15-section hands-on tour of all sct features,
  structured as numbered demo scenes for the Remotion demo. Covers
  ndjson → sqlite → parquet → markdown → embed → semantic → mcp →
  tui/gui → diff/info/completions, with command examples, timings,
  and a UK layered-build section.
- specs/spec.md: adds a "Documentation maintenance" section specifying
  when walkthrough.md must be updated and noting its role as Remotion
  demo source material.

https://claude.ai/code/session_0173FhypUtGpoaAs5jrWezbv ([f59f3e7](https://github.com/pacharanero/sct/commit/f59f3e7a574964b85ed0f0b094a351f9caae7a08))

- Merge pull request #5 from pacharanero/claude/create-walkthrough-docs-BFclx

Add comprehensive walkthrough documentation and spec updates ([78168ab](https://github.com/pacharanero/sct/commit/78168ab34a24d132a093d958effe67bdd8417de5))

- Add docs/vector-search-landscape.md: SNOMED vector search ecosystem review

Comprehensive landscape of existing SNOMED CT tooling with vector/semantic
search capability: production servers (Snowstorm, Hermes, Ontoserver, JSL),
research embedding models (SapBERT, CODER, HiT, SNOBERT), clinical NLP tools
(MedCAT v2, scispaCy), RAG prototypes, and downloadable pre-computed
embeddings. Includes a capability comparison table and implications for sct,
notably the recommendation to support SapBERT as an embedding model option.

https://claude.ai/code/session_0173FhypUtGpoaAs5jrWezbv ([07a7ad9](https://github.com/pacharanero/sct/commit/07a7ad9ea01f25deb7343afa1d58a0cbf387d4d7))

- Merge remote-tracking branch 'origin/claude/create-walkthrough-docs-BFclx' ([6ae5cf9](https://github.com/pacharanero/sct/commit/6ae5cf943f37f7a5ebebaa8c02b0bfc8f266eae0))

- Switch docs site to Zensical ([ab3f9b6](https://github.com/pacharanero/sct/commit/ab3f9b65e247bc81d6c12d3265e2183c2e69b9a8))

- Bump version to 0.3.1 ([521d1b3](https://github.com/pacharanero/sct/commit/521d1b3162c62b5fb9b2050d8d80ddde34b4218f))

## [0.3.0] - 2026-03-28

### Bug fixes

- **mcp**: Echo client protocol version to fix 30s timeout with Claude Code 2.x ([dd91219](https://github.com/pacharanero/sct/commit/dd91219d088e9beedc839eff434ff9acb833b4a7))

- **mcp**: Support newline-delimited JSON transport (MCP spec 2025-11-25) ([6b9b52a](https://github.com/pacharanero/sct/commit/6b9b52a6e6b8f0e964dcb225cdbe199a063dea6d))

- Bench suite — global propagation and printf format string bugs ([55db6f4](https://github.com/pacharanero/sct/commit/55db6f454bd95605383283a918e610b03c759842))

- **gui**: Join concepts table to get hierarchy column in search ([07bace3](https://github.com/pacharanero/sct/commit/07bace39722ad08f0fad5cddc39f854c90293641))

### CI

- Update actions/checkout v4→v6, actions/cache v4→v5 ([bc9fd60](https://github.com/pacharanero/sct/commit/bc9fd6077854e5e237dc15d2e10a9a5e26307bd4))

- Add release workflow for Linux x86_64, macOS arm64/x86_64 binaries ([84b7ea5](https://github.com/pacharanero/sct/commit/84b7ea59191b973e0b0faf4a71d88b494dd786b5))

### Chores

- CI, docs, roadmap, queries ([9e443bd](https://github.com/pacharanero/sct/commit/9e443bda5913b68817e3feed227d4ed87ff582af))

- Update roadmap to reflect completed milestones, delete resolved queries ([82aa837](https://github.com/pacharanero/sct/commit/82aa83773162c40d934bc0be8f7af4031da4eaf3))

- Add *.db to .gitignore to exclude database files from version control ([c2502f5](https://github.com/pacharanero/sct/commit/c2502f57f9680ba96976b46df7370332c9a28800))

- Trim roadmap to outstanding work only, add next steps ([9aca79f](https://github.com/pacharanero/sct/commit/9aca79f0054f554e6c7bc6737db1229bfea37948))

- Add *.arrow to .gitignore to exclude Arrow files from version control ([6d517ec](https://github.com/pacharanero/sct/commit/6d517ec37575f2d89d4a4c4a3b70927edf952a0f))

- Upgrade all deps to latest stable ([bfe1aba](https://github.com/pacharanero/sct/commit/bfe1abaed565c9bafeda08692a1279d2a1db9222))

- Add *.db-shm and *.db-wal to gitignore ([12fa3ba](https://github.com/pacharanero/sct/commit/12fa3ba4378f9ad8cb68555cec0af4875d4228c9))

- Crates.io publishing, roadmap updates, licence ([ff2ec18](https://github.com/pacharanero/sct/commit/ff2ec1855f125416948f2ae30f435203ef40446a))

- Update GitHub Actions to latest stable versions ([a315738](https://github.com/pacharanero/sct/commit/a3157384efebc6c2f8a1a1e7f6aff3789eee3752))

### Documentation

- Add docs/ per subcommand, README as index ([3704497](https://github.com/pacharanero/sct/commit/370449713685e17f1cdcb13e94e6d5c206d2fe19))

- Sync spec.md with codebase; README subcommands as TOC ([837ec18](https://github.com/pacharanero/sct/commit/837ec1843672263effb3c4fa96c82f6669c3d1b2))

- Fix formatting in mcp.md and sqlite.md for consistency ([f9b4a59](https://github.com/pacharanero/sct/commit/f9b4a59f07692e9aa8cb81f26cfccecbc5fd560c))

- Address docs-improvements.md review points ([68d07e7](https://github.com/pacharanero/sct/commit/68d07e7429d023b05fb9e0fd456da68a5d9af138))

- Add tui and gui usage documentation ([f359729](https://github.com/pacharanero/sct/commit/f35972904cc29517a07dd4fbdd1f06f2a8ab93cd))

- Add completions subcommand documentation ([38fe3b2](https://github.com/pacharanero/sct/commit/38fe3b252fda3f9ba9f8e3f836070f2e39617219))

- **ndjson**: Update to reflect .zip input support ([cf41ae8](https://github.com/pacharanero/sct/commit/cf41ae828117317b244e05cfe892ac0908b63371))

### Features

- Add subcommand architecture + sqlite/parquet/markdown/mcp commands ([fee6517](https://github.com/pacharanero/sct/commit/fee65176a462561fb64115090efc468fbbd8e7eb))

- Add CI workflow and dependabot configuration for GitHub Actions ([51bb069](https://github.com/pacharanero/sct/commit/51bb0694c5a25eb906737e9caca38bddefbf4525))

- **markdown**: Add --mode hierarchy flag for one-file-per-hierarchy output ([b4dffde](https://github.com/pacharanero/sct/commit/b4dffdeca167ef844cd3ed1c7694a323b5070cdd))

- **mcp**: Validate schema_version on startup, warn or refuse if DB is too new ([32d31eb](https://github.com/pacharanero/sct/commit/32d31eb8217d5c7b7fe11936a5183e4fdb68d35b))

- **embed**: Implement Ollama HTTP embeddings with Arrow IPC output ([e2f8efc](https://github.com/pacharanero/sct/commit/e2f8efca70371aef0c8b8f334cd786142df30bbb))

- Add sct info and sct diff subcommands ([0e8083e](https://github.com/pacharanero/sct/commit/0e8083e3fd86ce5bd10c4fcfca5695643f7b46d1))

- Add sct lexical and sct semantic search commands ([bf602dd](https://github.com/pacharanero/sct/commit/bf602dd718208b7d9714e20db1311dddd923f6c8))

- Add shell completions (bash, zsh, fish, powershell, elvish) ([ae9793e](https://github.com/pacharanero/sct/commit/ae9793eff67ba55dd6d44c680558968bdfa2d1ee))

- Bench/ suite — automated local vs FHIR terminology server benchmarking ([ffd000b](https://github.com/pacharanero/sct/commit/ffd000b3aa25d299cd1c75e83ebd19c0a9544612))

- Timestamped benchmark filenames in benchmarks/ directory ([8325f82](https://github.com/pacharanero/sct/commit/8325f8293a762bbbc9d7573af631e474a2f984b6))

- Microsecond resolution + environment section at top of benchmark files ([bd2c99d](https://github.com/pacharanero/sct/commit/bd2c99da49652d165a440d2399c7609f83b4e8e7))

- Add sct tui and sct gui interactive exploration interfaces ([f0e8b11](https://github.com/pacharanero/sct/commit/f0e8b110aa7b44ce4cad1937b6b9e2cd4a84d5d2))

- **gui**: Add support for serving HTML from a specified file in development mode ([46f2535](https://github.com/pacharanero/sct/commit/46f253511f2c4e322208de524c1c1f2403da85ee))

- **ndjson**: Auto-extract RF2 .zip archives ([8e1efaa](https://github.com/pacharanero/sct/commit/8e1efaaf9b5dd1bf21424eacd2281d3374873d25))

### Other

- Initial commit: sct Layer 1 RF2-to-NDJSON converter ([b9481d3](https://github.com/pacharanero/sct/commit/b9481d3fbe0983916ff1a7e80a75903d376f58dc))

- Remove redundant sct/.gitignore ([40cf4b3](https://github.com/pacharanero/sct/commit/40cf4b39facb6e433d6e8190b9abc35b422ed9a8))

- Add Quick Start section to README ([05db422](https://github.com/pacharanero/sct/commit/05db4222b177d29cb052ecb537b7227b1894e6e2))

- Add .gitignore for downloads and update main .gitignore ([64b1c17](https://github.com/pacharanero/sct/commit/64b1c1786064fdabba14a84602b395786fc13b4a))

- Update clone URL in README for correct repository reference ([7aaf0f5](https://github.com/pacharanero/sct/commit/7aaf0f5ddac14631f1f9dea9cf88dbf8e2566726))

- Comprehensive specs ([757e98c](https://github.com/pacharanero/sct/commit/757e98cbc5e52ab050486ac687bbbc88467820c4))

- Benchmarks and reasoning ([e57607f](https://github.com/pacharanero/sct/commit/e57607fa75d43ea14e6a0848b514dca7c234927e))

- Remove outdated documentation files: BENCHMARKS.md, roadmap.md, spec.md, and why-build-this.md ([8e6c5cf](https://github.com/pacharanero/sct/commit/8e6c5cf9fba8bf025c1c33ce7592f5f7b6d4447b))

- Bump version ([b5180ed](https://github.com/pacharanero/sct/commit/b5180edacde9f7e3244341ec7b277d7e3dde08e2))

### Refactor

- Clean up formatting and improve readability in multiple command files ([b138d9c](https://github.com/pacharanero/sct/commit/b138d9cc4db285c420f54a1908a53d8552e7bae1))

### Tests

- Unit tests for rf2 parsing and builder logic (19 tests) ([dc9948c](https://github.com/pacharanero/sct/commit/dc9948c14612d54f6cb6a66aa61eb5a7201f4c04))


