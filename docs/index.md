# Search SNOMED&nbsp;CT locally {#sct}

`sct` turns a SNOMED CT release into a searchable database on your computer. For example, “heart attack” is a synonym for `22298006 |Myocardial infarction|`.

[SNOMED CT primer](primer.md) · [First search](#run-your-first-search)

## Install

Install one open-source Rust binary. Local search needs no Java, Elasticsearch or Docker.

=== ":material-apple: macOS"

    **Homebrew** (recommended)

    ```bash
    brew tap pacharanero/tap
    brew install sct
    ```

    **Shell installer** - auto-detects your chip, verifies the checksum, installs to `~/.local/bin`:

    ```bash
    curl -fsSL https://raw.githubusercontent.com/pacharanero/sct/main/install.sh | sh
    ```

    **Disk image** - download the `.dmg` for your Mac, open it, and drag `sct` onto a folder on your `PATH`:

    [:material-download: Apple Silicon (.dmg)](https://github.com/pacharanero/sct/releases/latest/download/sct-macos-aarch64.dmg){ .md-button }
    [:material-download: Intel (.dmg)](https://github.com/pacharanero/sct/releases/latest/download/sct-macos-x86_64.dmg){ .md-button }

    !!! warning "Unsigned for now"
        The `.dmg` is not yet notarized. On first run, **right-click `sct` → Open**, or clear the quarantine flag: `xattr -d com.apple.quarantine ./sct`.

=== ":material-linux: Linux"

    The package commands below are for x86_64. On ARM64, replace `x86_64` with `aarch64` in both the download and install commands.

    **Debian / Ubuntu** (`.deb`)

    ```bash
    curl -fLO https://github.com/pacharanero/sct/releases/latest/download/sct-linux-x86_64.deb
    sudo apt install ./sct-linux-x86_64.deb
    ```

    **Fedora / RHEL / openSUSE** (`.rpm`)

    ```bash
    curl -fLO https://github.com/pacharanero/sct/releases/latest/download/sct-linux-x86_64.rpm
    sudo dnf install ./sct-linux-x86_64.rpm
    ```

    **Homebrew**

    ```bash
    brew tap pacharanero/tap
    brew install sct
    ```

    **Arch Linux ([AUR](https://aur.archlinux.org/packages/sct-rs-bin))**

    ```bash
    yay -S sct-rs-bin
    ```

    **Shell installer** - auto-detects your architecture, verifies the checksum, installs to `~/.local/bin`:

    ```bash
    curl -fsSL https://raw.githubusercontent.com/pacharanero/sct/main/install.sh | sh
    ```

=== ":material-microsoft-windows: Windows"

    **PowerShell installer** (recommended for Windows x86_64). Open PowerShell from the Start menu and run:

    ```powershell
    iwr -useb https://raw.githubusercontent.com/pacharanero/sct/main/install.ps1 | iex
    ```

    It downloads `sct`, verifies its checksum, installs it to `%LOCALAPPDATA%\sct\bin`, and **offers to add that folder to your PATH** (just press Enter to accept) - no manual PATH editing. Open a new terminal afterwards and run `sct --version`.

    **Scoop** - if you already use the [Scoop](https://scoop.sh) package manager (handy for one-command updates later):

    ```powershell
    scoop bucket add pacharanero https://github.com/pacharanero/scoop
    scoop install sct
    ```

    **Manual `.exe`** (advanced) - download [`sct-windows-x86_64.exe`](https://github.com/pacharanero/sct/releases/latest/download/sct-windows-x86_64.exe), put it in a folder that is already on your `PATH`, and run `sct` from a terminal. The one-line installer above handles this PATH step for you.

    !!! warning "Unsigned for now"
        `sct` is not yet Authenticode-signed, so Windows SmartScreen may warn on first run - choose **More info → Run anyway**. (Code-signing and a `winget` package are planned.)

=== ":material-language-rust: Cargo"

    On any platform with a [Rust toolchain](https://rustup.rs) (stable 1.89+):

    ```bash
    cargo install sct-rs
    ```

    Or grab a prebuilt binary without compiling, via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

    ```bash
    cargo binstall sct-rs
    ```

    Build from a clone. `sct serve` and `sct tui` are included by default; add optional extras (`gui`, `dmwb`, `diagram-svg`, or `full`) as needed:

    ```bash
    git clone https://github.com/pacharanero/sct && cd sct
    cargo install --path . --features full
    ```

For manual downloads, compare the file's SHA-256 checksum with `SHA256SUMS` on the [Releases page](https://github.com/pacharanero/sct/releases). Check that your terminal can find `sct`:

```bash
sct --version
```

## Run your first search

[Get a SNOMED CT release](walkthrough/getting-started.md#get-snomed-rf2-data) in Release Format 2 (RF2). The terminology is [licensed separately](sdk/data-licensing.md). If you already have a ZIP, use a new working directory and replace `release.zip` with the path to your file.

```bash
sct ndjson --rf2 release.zip --output snomed.ndjson
sct sqlite --ndjson snomed.ndjson --output snomed.db
sct lexical --db snomed.db "heart attack"
```

The first two commands build the files once per release. Repeat the [text search](commands/lexical.md) with another phrase, or [look up a concept](commands/lookup.md) by its identifier. In the UK edition, this example shows the record for myocardial infarction:

```bash
sct lookup --db snomed.db 22298006
```

## Explore your release

- Follow the [walkthrough](walkthrough/index.md) to query SQLite, export Parquet or generate Markdown.
- Try [typo-tolerant search](commands/fst.md) or [semantic search with Ollama](commands/semantic.md).
- Build [code lists](commands/codelist.md) with [Expression Constraint Language (ECL)](commands/ecl.md).
- Browse relationships in the [terminal](commands/tui.md) or [experimental web interface](commands/gui.md).
- Connect an application through the [SDK](sdk/index.md) or an AI assistant through the [MCP server](commands/mcp.md).

[Browse all commands](commands/index.md), read [why I built sct](why/why-build-this.md) or compare [performance benchmarks](benchmarks.md).

## Run a terminology server

[Deploy a FHIR R4 server with Docker Compose](deploy/index.md) or run [`sct serve`](commands/serve.md) against your local database. The server supports operations including `$lookup`, `$expand`, `$subsumes` and `$translate`.

`sct serve` v0.31.0 passed 593 of 597 executed HL7 general terminology tests (99.3%) and all 103 SNOMED CT ECL tests on the licensed test subontology. The HL7 Validator found no structural errors in eight sample responses. [Test versions, four failures and limits of the evidence](fhir-conformance-benchmarks.md).

## Command-line contracts

Commands reserve stdout for data and stderr for diagnostics and human-facing hints. A completed command exits `0`; an unresolved single-item lookup exits `1`; and command-line usage errors exit `2`. A search with no matches is still successful: text and ID output leave stdout empty while the hint goes to stderr, and structured formats emit an empty collection. Commands with domain-specific status codes document their exceptions, such as `sct trud check` using `2` when a newer release is available.
