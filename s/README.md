# Developer scripts

Run these from a Git checkout with Bash. Install [Rust via rustup](https://rustup.rs/) for the Cargo commands. The toolchain is pinned in `rust-toolchain.toml`.

| Command | Purpose |
| --- | --- |
| `s/build` | Build the locked release binary at `target/release/sct`. Add `--features full` for optional features. |
| `s/test` | Run `cargo test`. Use `s/test --test serve` for server integration tests. |
| `s/lint` | Check formatting and run Clippy on all targets with warnings denied. Extra arguments go to Clippy, e.g. `--features dmwb`. |
| `s/install` | Install the local CLI on your PATH. See the script header for optional features. |
| `s/install-hooks` | Enable the tracked pre-commit hook for this clone. It runs `s/lint` for Rust-related changes. |
| `s/docs` | Serve the docs with hot reload. Install `requirements.txt` in a Python virtual environment first. |
| `s/check-docs-nav` | Check that documentation pages and navigation agree. |
| `s/snowstorm-lite` | Manage the local Docker benchmark comparator. Run `s/snowstorm-lite status` to check it. |
| `s/version++` | Maintainer-only release command. Use `s/version++ patch --pr` for protected `main`. It bumps the version, regenerates the changelog and opens a PR. |

See [the full pre-commit checks](../AGENTS.md#before-every-commit). CI also checks RustSec advisories. To reproduce that job, install `cargo-audit` 0.23.0 and run `cargo audit --file` with each of `Cargo.lock`, `python/Cargo.lock` and `tests/downstream-sdk/Cargo.lock` from the repository root.
