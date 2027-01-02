# sct gui `experimental!` :lucide-test-tube

Browser-based UI for exploring SNOMED CT. Starts a local web server bound to `127.0.0.1` and opens your browser automatically.

Same data as [`sct tui`](tui.md) - search, concept detail, hierarchy browsing, IS-A navigation - in a point-and-click interface with a graph visualisation tab.

> **Optional feature.** `sct gui` is not included in the default binary. Build with `--features gui` (see [Installation](#installation)).

---

## Usage

```bash
sct gui [--db <PATH>] [--port <PORT>] [--no-open] [--dev-html <FILE>]
```

## Options

| Flag | Default | Description |
|---|---|---|
| `--db <PATH>` | discovered (see [Path resolution](../path-resolution.md)) | SQLite database produced by `sct sqlite`. |
| `--port <PORT>` | `8420` | TCP port to listen on. Use `0` to let the OS choose a free port. The startup message shows the bound URL. |
| `--no-open` | *(flag)* | Start the server but do not open a browser window. |
| `--dev-html <FILE>` | *(embedded UI)* | Development only: serve the UI from this HTML file instead of the version embedded in the binary. Changes are visible on browser refresh without recompiling. |

---

## Example

```bash
# Start with defaults - opens http://127.0.0.1:8420 in the browser.
# Discovers a DB from cwd → $SCT_DATA_HOME/data - see Path resolution.
sct gui

# Specify a database and port
sct gui --db /data/snomed.db --port 9000

# Start headless (e.g. in a remote session or CI)
sct gui --no-open
# then open http://127.0.0.1:8420 in your browser or forward the port

# Use an environment variable for the database path
SCT_DB=/data/snomed.db sct gui
```

Stop the server with `Ctrl-C`.

---

## Interface

The GUI embeds the page in the binary and loads styling and graph scripts from public CDNs. The **Detail** and **Graph** tabs share the selected concept. On narrow screens, use **Search** to return to the results and **Concept** to return to the selection.

### Detail tab

The detail view shows the preferred term, FSN, synonyms, hierarchy path, inferred parents and attributes, and child count. Select a linked concept to navigate.

#### Stated OWL axioms

Search for `22298006`, select Myocardial infarction and expand **Stated OWL axioms** below the inferred relationships. Each branch preserves the order and nesting of the original operands. Select an underlined `|preferred term|` to inspect that concept. **Back** returns to the previous selection. The section stays open as you browse.

Expand **RF2 expression** to see the source member identifier and original expression. An unparsed member shows its diagnostic and source immediately. A bare SCTID means there is no suitable term to display.

**No active axioms** means this Snapshot has no active axiom for that concept. **Unavailable** means the database lacks a verified OWL import. See [how to build a database with OWL expressions](lookup.md#stated-owl-axioms). A read error appears separately and leaves the inferred relationships visible.

### Graph tab

D3 force-directed graph of the inferred IS-A neighbourhood around the currently selected concept. Stated axioms do not add graph edges.

- **Focal concept** displayed at the centre
- **Parent concepts** shown above, connected by IS-A edges
- **Up to 50 children** shown below

Nodes are draggable; the graph supports zoom and pan. Click any node to navigate to that concept and reload the graph around it.

### Hierarchy browser

Filter the results list to a specific top-level hierarchy (Clinical finding, Procedure, Body structure, etc.).

---

## API

The server exposes a JSON API consumed by the embedded frontend. All routes are read-only and bound to `127.0.0.1` only.

| Endpoint | Description |
|:---|:---|
| `GET /` | Embedded SPA (index.html) |
| `GET /api/search?q=<TERM>&limit=<N>` | FTS5 search; returns id, preferred_term, fsn, hierarchy. The limit defaults to 20 and is capped at 100. Zero returns HTTP 400. |
| `GET /api/concept/:id` | Concept detail by SCTID, including stated OWL axioms and inferred relationships |
| `GET /api/children/:id` | Immediate IS-A children (up to 200) |
| `GET /api/parents/:id` | Direct parents |
| `GET /api/hierarchy` | List of top-level hierarchy names |
| `GET /api/graph/:id` | IS-A neighbourhood graph (focal + parents + up to 50 children) |

`GET /api/concept/:id` returns `owl.status` as `available`, `unavailable` or `read_error`. Only `available` includes `owl.terms` and `owl.axioms`, in the same shape as [`lookup --owl -f json`](lookup.md#stated-owl-axioms). Each member has its original `owl_expression` and either an `axiom` tree or a `parse_error`. `descendants_count` excludes the selected concept and is `null` if the count could not be read.

### Example API calls

```bash
# Search
curl 'http://127.0.0.1:8420/api/search?q=heart+attack&limit=5'

# Concept detail
curl 'http://127.0.0.1:8420/api/concept/22298006'

# Children of Diabetes mellitus
curl 'http://127.0.0.1:8420/api/children/73211009'

# Graph data for a concept
curl 'http://127.0.0.1:8420/api/graph/22298006'
```

### Graph response shape

```json
{
  "focal_id": "22298006",
  "nodes": [
    {"id": "22298006", "label": "Myocardial infarction", "type": "focal"},
    {"id": "414545008", "label": "Ischaemic heart disease", "type": "parent"},
    {"id": "57054005",  "label": "Acute myocardial infarction", "type": "child"}
  ],
  "edges": [
    {"source": "414545008", "target": "22298006"},
    {"source": "22298006",  "target": "57054005"}
  ],
  "parent_count": 2,
  "child_count": 14
}
```

---

## FTS5 query syntax

The search bar accepts plain terms as well as FTS5 expressions:

| Input | Behaviour |
|:---|:---|
| `diabetes` | Prefix match - finds `diabetes`, `diabetic`, etc. |
| `heart attack` | Exact phrase match |
| `"heart attack"` | Explicit phrase match |
| `diabetes* OR hypertension` | Boolean OR |

---

## Security

The server binds exclusively to `127.0.0.1` - it is not accessible from other machines on the network. It is read-only (no write routes). Do not expose the port externally.

---

## Installation

`sct gui` is gated behind the `gui` Cargo feature to keep the default binary small. It adds [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs), and [open](https://github.com/Byron/open-rs) as dependencies.

```bash
# Build with GUI support
cargo install --path sct --features gui

# Build everything (serve + tui + gui + dmwb + diagram SVG)
cargo install --path sct --features full
```

---

## Prerequisites

Requires a SNOMED CT SQLite database. The simplest way to produce one is:

```bash
sct trud download --edition uk_monolith --pipeline
```

The pipeline writes a `.db` under `~/.local/share/sct/data/` that `sct gui` auto-discovers. See [Path resolution](../path-resolution.md).

Alternatively, build one explicitly:

```bash
sct sqlite --ndjson snomed.ndjson --output snomed.db
```

---

## See also

- [`sct tui`](tui.md) - keyboard-driven terminal UI, same data, no browser required
- [`sct lexical`](lexical.md) - CLI keyword search
- [`sct mcp`](mcp.md) - expose the database to an AI assistant
