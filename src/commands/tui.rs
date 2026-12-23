// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct tui` - Keyboard-driven terminal UI for SNOMED CT exploration.
//!
//! Layout: three panels - hierarchy list (top-left), search/results (bottom-left),
//! concept detail (right). Navigate with Tab/←→, search with /, quit with q.
//!
//! Requires the `tui` Cargo feature: `cargo build --features tui`

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use rusqlite::{params, Connection};
use std::{io, path::PathBuf, time::Duration};

use super::explorer::{concept_detail, open_db, ConceptDetail, StatedAxioms};
use crate::commands::size::{estimate_sizes, fmt_bytes, SizeEstimate, DEFAULT_SAMPLE};
use crate::format::single_line;
use crate::humanize::{fmt_count, plural_count};
use crate::owl::Node;
use crate::sdk::{OwlDefinition, ParsedAxiom, SctError};

#[derive(Parser, Debug)]
pub struct Args {
    /// Path to the SNOMED CT SQLite database produced by `sct sqlite`.
    /// See `docs/path-resolution.md` for the discovery order when omitted.
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    pub db: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let db_path = crate::paths::resolve_db(args.db.as_deref())?.path;
    let conn = open_db(&db_path)?;
    crate::ecl::warn_if_tct_unusable(&conn, "TUI transitive hierarchy navigation")?;

    let mut app = App::new(conn)?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    result
}

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ConceptSummary {
    id: String,
    preferred_term: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Focus {
    Hierarchy,
    Search,
    Detail,
}

struct App {
    conn: Connection,
    // Hierarchy panel
    hierarchies: Vec<(String, u64)>,
    hierarchy_state: ListState,
    // Search panel
    search_query: String,
    search_results: Vec<ConceptSummary>,
    results_state: ListState,
    searching: bool,
    last_queried: String,
    // Detail panel
    current_concept: Option<ConceptDetail>,
    detail_error: Option<String>,
    detail_scroll: u16,
    show_size: bool,
    size_estimate: Option<SizeEstimate>,
    show_owl: bool,
    // Navigation
    history: Vec<String>,
    focus: Focus,
    should_quit: bool,
}

impl App {
    fn new(conn: Connection) -> Result<Self> {
        let hierarchies = load_hierarchies(&conn)?;
        let mut app = App {
            conn,
            hierarchies,
            hierarchy_state: ListState::default(),
            search_query: String::new(),
            search_results: Vec::new(),
            results_state: ListState::default(),
            searching: false,
            last_queried: String::new(),
            current_concept: None,
            detail_error: None,
            detail_scroll: 0,
            show_size: false,
            size_estimate: None,
            show_owl: false,
            history: Vec::new(),
            focus: Focus::Hierarchy,
            should_quit: false,
        };
        if !app.hierarchies.is_empty() {
            app.hierarchy_state.select(Some(0));
        }
        Ok(app)
    }

    fn run_search(&mut self) {
        if self.search_query == self.last_queried {
            return;
        }
        self.last_queried = self.search_query.clone();
        if self.search_query.trim().is_empty() {
            self.search_results.clear();
            self.results_state.select(None);
            return;
        }
        match search_concepts(&self.conn, &self.search_query, 50) {
            Ok(results) => {
                self.search_results = results;
                if !self.search_results.is_empty() {
                    self.results_state.select(Some(0));
                } else {
                    self.results_state.select(None);
                }
            }
            Err(_) => {
                self.search_results.clear();
                self.results_state.select(None);
            }
        }
    }

    fn load_hierarchy_concepts(&mut self, hierarchy: String) {
        self.search_query.clear();
        self.last_queried.clear();
        if let Ok(results) = fetch_hierarchy_concepts(&self.conn, &hierarchy, 200) {
            self.search_results = results;
            if !self.search_results.is_empty() {
                self.results_state.select(Some(0));
            } else {
                self.results_state.select(None);
            }
        }
    }

    fn select_concept(&mut self, id: &str) {
        if let Some(current) = &self.current_concept {
            if current.id != id {
                if self.history.len() >= 20 {
                    self.history.remove(0);
                }
                self.history.push(current.id.clone());
            }
        }
        self.load_concept(id);
    }

    fn load_concept(&mut self, id: &str) {
        self.detail_scroll = 0;
        self.detail_error = None;
        self.current_concept = match concept_detail(&self.conn, id) {
            Ok(Some(detail)) => Some(detail),
            Ok(None) => {
                self.detail_error = Some(format!("Concept {} not found.", single_line(id)));
                None
            }
            Err(_) => {
                self.detail_error = Some(format!("Could not read concept {}.", single_line(id)));
                None
            }
        };
        self.update_size();
    }

    fn update_size(&mut self) {
        self.size_estimate = self
            .current_concept
            .as_ref()
            .filter(|_| self.show_size)
            .and_then(|c| estimate_sizes(&self.conn, &c.id, DEFAULT_SAMPLE).ok());
    }

    fn go_back(&mut self) {
        if let Some(id) = self.history.pop() {
            self.load_concept(&id);
        }
    }
}

// ---------------------------------------------------------------------------
// DB queries
// ---------------------------------------------------------------------------

fn load_hierarchies(conn: &Connection) -> Result<Vec<(String, u64)>> {
    let mut stmt = conn.prepare(
        "SELECT hierarchy, COUNT(*) FROM concepts \
         WHERE hierarchy IS NOT NULL AND hierarchy != '' \
         GROUP BY hierarchy \
         ORDER BY hierarchy",
    )?;
    let hierarchies: Vec<(String, u64)> = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
        })?
        .filter_map(|r| r.ok())
        .collect();

    if hierarchies.is_empty() {
        // Filtered/subset DB has no hierarchy labels — show a single catch-all entry
        let total: u64 = conn
            .query_row("SELECT COUNT(*) FROM concepts", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap_or(0) as u64;
        Ok(vec![("(All concepts)".to_string(), total)])
    } else {
        Ok(hierarchies)
    }
}

fn sanitise_fts(q: &str) -> String {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Pass through if caller already wrote an FTS5 expression
    if trimmed.contains(" OR ")
        || trimmed.contains(" AND ")
        || trimmed.contains('*')
        || trimmed.contains('"')
    {
        return trimmed.to_string();
    }
    if trimmed.contains(' ') {
        format!("\"{}\"", trimmed)
    } else {
        format!("{}*", trimmed)
    }
}

fn search_concepts(conn: &Connection, query: &str, limit: usize) -> Result<Vec<ConceptSummary>> {
    let safe = sanitise_fts(query);
    if safe.is_empty() {
        return Ok(vec![]);
    }
    let mut stmt = conn.prepare(
        "SELECT id, preferred_term FROM concepts_fts \
         WHERE concepts_fts MATCH ?1 ORDER BY rank LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![safe, limit as i64], |row| {
            Ok(ConceptSummary {
                id: row.get(0)?,
                preferred_term: row.get(1)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

fn fetch_hierarchy_concepts(
    conn: &Connection,
    hierarchy: &str,
    limit: usize,
) -> Result<Vec<ConceptSummary>> {
    // "(All concepts)" is a synthetic sentinel emitted when no hierarchy labels exist
    if hierarchy == "(All concepts)" {
        let mut stmt = conn
            .prepare("SELECT id, preferred_term FROM concepts ORDER BY preferred_term LIMIT ?1")?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(ConceptSummary {
                    id: row.get(0)?,
                    preferred_term: row.get(1)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        return Ok(rows);
    }

    let mut stmt = conn.prepare(
        "SELECT id, preferred_term FROM concepts \
         WHERE hierarchy = ?1 ORDER BY preferred_term LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![hierarchy, limit as i64], |row| {
            Ok(ConceptSummary {
                id: row.get(0)?,
                preferred_term: row.get(1)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

// ---------------------------------------------------------------------------
// Event loop
// ---------------------------------------------------------------------------

fn run_app<B: ratatui::backend::Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()>
where
    <B as ratatui::backend::Backend>::Error: Send + Sync + 'static,
{
    loop {
        terminal.draw(|f| render(f, app))?;

        if event::poll(Duration::from_millis(150))? {
            if let Event::Key(key) = event::read()? {
                // Windows reports separate Press and Release events for every
                // keystroke; Unix ttys normally only report Press. Filtering
                // on kind avoids handling each key twice on Windows.
                if key.kind == KeyEventKind::Press {
                    handle_key(app, key.code, key.modifiers);
                }
            }
        } else {
            // Debounce: fire search after 150 ms idle
            app.run_search();
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn handle_key(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    // Ctrl-C always quits
    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    if app.searching {
        match code {
            KeyCode::Esc => {
                app.searching = false;
                app.focus = Focus::Search;
            }
            KeyCode::Enter => {
                app.searching = false;
                app.run_search();
                app.focus = Focus::Search;
            }
            KeyCode::Char(c) => app.search_query.push(c),
            KeyCode::Backspace => {
                app.search_query.pop();
            }
            _ => {}
        }
        return;
    }

    match code {
        KeyCode::Char('q') | KeyCode::Char('Q') => app.should_quit = true,

        KeyCode::Char('/') => {
            app.searching = true;
            app.focus = Focus::Search;
        }

        KeyCode::Tab => {
            app.focus = match app.focus {
                Focus::Hierarchy => Focus::Search,
                Focus::Search => Focus::Detail,
                Focus::Detail => Focus::Hierarchy,
            };
        }

        KeyCode::Left => {
            app.focus = match app.focus {
                Focus::Detail => Focus::Search,
                _ => Focus::Hierarchy,
            };
        }
        KeyCode::Right => {
            app.focus = match app.focus {
                Focus::Hierarchy => Focus::Search,
                _ => Focus::Detail,
            };
        }

        KeyCode::Up => match app.focus {
            Focus::Hierarchy => list_up(&mut app.hierarchy_state, app.hierarchies.len()),
            Focus::Search => list_up(&mut app.results_state, app.search_results.len()),
            Focus::Detail => app.detail_scroll = app.detail_scroll.saturating_sub(1),
        },
        KeyCode::Down => match app.focus {
            Focus::Hierarchy => list_down(&mut app.hierarchy_state, app.hierarchies.len()),
            Focus::Search => list_down(&mut app.results_state, app.search_results.len()),
            Focus::Detail => app.detail_scroll = app.detail_scroll.saturating_add(1),
        },
        KeyCode::Home if app.focus == Focus::Detail => app.detail_scroll = 0,
        KeyCode::PageUp if app.focus == Focus::Detail => {
            app.detail_scroll = app.detail_scroll.saturating_sub(10);
        }
        KeyCode::PageDown if app.focus == Focus::Detail => {
            app.detail_scroll = app.detail_scroll.saturating_add(10);
        }

        KeyCode::Enter => match app.focus {
            Focus::Hierarchy => {
                if let Some(i) = app.hierarchy_state.selected() {
                    if let Some((h, _)) = app.hierarchies.get(i).cloned() {
                        app.load_hierarchy_concepts(h);
                        app.focus = Focus::Search;
                    }
                }
            }
            Focus::Search => {
                if let Some(i) = app.results_state.selected() {
                    if let Some(r) = app.search_results.get(i).cloned() {
                        app.select_concept(&r.id);
                        app.focus = Focus::Detail;
                    }
                }
            }
            Focus::Detail => {}
        },

        KeyCode::Char('b') => app.go_back(),
        KeyCode::Char('h') => app.focus = Focus::Hierarchy,
        KeyCode::Char('s') => {
            app.show_size = !app.show_size;
            app.update_size();
            app.detail_scroll = 0;
        }
        KeyCode::Char('o') if app.current_concept.is_some() => {
            app.show_owl = !app.show_owl;
            app.focus = Focus::Detail;
            app.detail_scroll = 0;
        }

        _ => {}
    }
}

fn list_up(state: &mut ListState, len: usize) {
    if len == 0 {
        return;
    }
    let i = state.selected().unwrap_or(0);
    state.select(Some(if i == 0 { len - 1 } else { i - 1 }));
}

fn list_down(state: &mut ListState, len: usize) {
    if len == 0 {
        return;
    }
    let i = state.selected().unwrap_or(0);
    state.select(Some((i + 1) % len));
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

const NHS_BLUE: Color = Color::Rgb(0, 48, 135);
const DIM: Color = Color::Rgb(140, 140, 140);
const CYAN: Color = Color::Cyan;
const YELLOW: Color = Color::Yellow;

fn focused_border(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::White)
    } else {
        Style::default().fg(DIM)
    }
}

fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);

    // Title bar
    let title = Paragraph::new(
        " sct - SNOMED CT Explorer  [/] search  [Tab] panels  [o] OWL  [s] size  [q] quit",
    )
    .style(Style::default().fg(Color::White).bg(NHS_BLUE));
    frame.render_widget(title, outer[0]);

    // Main: left 30 % + right 70 %
    let main = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(outer[1]);

    // Left column: hierarchy (45 %) + search (55 %)
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(main[0]);

    render_hierarchy(frame, app, left[0]);
    render_search(frame, app, left[1]);
    render_detail(frame, app, main[1]);

    // Status bar
    let status = Paragraph::new(if app.focus == Focus::Detail {
        " [↑↓] scroll  [PgUp/PgDn] page  [Home] top  [o] stated OWL  [b] back  [q] quit"
    } else {
        " [/] search  [↑↓] navigate  [Enter] select  [Tab] panels  [b] back  [q] quit"
    })
    .style(Style::default().fg(DIM).bg(Color::Rgb(20, 20, 30)));
    frame.render_widget(status, outer[2]);
}

fn render_hierarchy(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::Hierarchy;
    let block = Block::default()
        .title(" HIERARCHY ")
        .borders(Borders::ALL)
        .border_style(focused_border(focused));

    let items: Vec<ListItem> = app
        .hierarchies
        .iter()
        .map(|(h, size)| ListItem::new(format!("  {} ({})", single_line(h), fmt_count(*size))))
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::default()
                .fg(Color::White)
                .bg(NHS_BLUE)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(list, area, &mut app.hierarchy_state);
}

fn render_search(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::Search;
    let searching = app.searching;

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    // Input box
    let input_display = if searching {
        format!(" {}_", app.search_query)
    } else if app.search_query.is_empty() {
        "  press / to search...".to_string()
    } else {
        format!(" {}", app.search_query)
    };

    let input_block = Block::default()
        .title(" SEARCH ")
        .borders(Borders::ALL)
        .border_style(if searching {
            Style::default().fg(CYAN)
        } else {
            focused_border(focused)
        });

    frame.render_widget(
        Paragraph::new(input_display)
            .block(input_block)
            .style(if searching {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(DIM)
            }),
        parts[0],
    );

    // Results
    let title = if app.search_results.is_empty() {
        " RESULTS ".to_string()
    } else {
        format!(" RESULTS ({}) ", app.search_results.len())
    };
    let results_block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(focused_border(focused));

    let items: Vec<ListItem> = app
        .search_results
        .iter()
        .map(|r| {
            ListItem::new(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    single_line(&r.preferred_term),
                    Style::default().fg(Color::White),
                ),
                Span::raw(" "),
                Span::styled(
                    format!("[{}]", single_line(&r.id)),
                    Style::default().fg(CYAN),
                ),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(results_block)
        .highlight_style(
            Style::default()
                .fg(Color::White)
                .bg(NHS_BLUE)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(list, parts[1], &mut app.results_state);
}

fn owl_summary(owl: &StatedAxioms) -> String {
    match owl {
        StatedAxioms::Unavailable => "unavailable".to_owned(),
        StatedAxioms::ReadError => "read failed".to_owned(),
        StatedAxioms::Available(definition) if definition.axioms.is_empty() => {
            "no active axioms in this snapshot".to_owned()
        }
        StatedAxioms::Available(definition) => {
            let unparsed = definition
                .axioms
                .iter()
                .filter(|entry| matches!(entry.parsed, ParsedAxiom::Unparsed { .. }))
                .count();
            let mut count = plural_count(definition.axioms.len() as u64, "active axiom");
            if unparsed != 0 {
                count.push_str(&format!(", {unparsed} unparsed"));
            }
            count
        }
    }
}

/// Give every operand its own line. A pair of annotated SCTIDs can easily
/// exceed the width of the detail pane, even on a wide terminal.
fn owl_node(lines: &mut Vec<Line<'_>>, definition: &OwlDefinition, node: &Node, depth: usize) {
    let indent = "  ".repeat(depth);
    match node {
        Node::Call {
            operator,
            arguments,
        } => {
            lines.push(Line::from(format!("{indent}{operator}(")));
            for arg in arguments {
                owl_node(lines, definition, arg, depth + 1);
            }
            lines.push(Line::from(format!("{indent})")));
        }
        Node::Concept { id } => {
            let mut line = Line::styled(format!("{indent}:{id}"), Style::default().fg(CYAN));
            if let Some(term) = definition.terms.get(id).filter(|t| crate::scg::is_term(t)) {
                line.push_span(Span::styled(
                    format!(" |{term}|"),
                    Style::default().fg(Color::White),
                ));
            }
            lines.push(line);
        }
        Node::Literal { literal } => lines.push(Line::from(format!("{indent}{literal}"))),
    }
}

fn owl_lines(owl: &StatedAxioms, expanded: bool) -> Vec<Line<'_>> {
    let mut lines = vec![Line::from(vec![
        Span::styled(
            "Stated OWL: ",
            Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::raw(owl_summary(owl)),
        Span::styled(
            if expanded { "  [o] hide" } else { "  [o] show" },
            Style::default().fg(DIM),
        ),
    ])];
    if !expanded {
        return lines;
    }
    match owl {
        StatedAxioms::Unavailable => lines.push(Line::from(SctError::OwlUnavailable.to_string())),
        StatedAxioms::ReadError => lines.push(Line::from(
            "Could not read the OWL data. Check the database or rebuild it with sct sqlite.",
        )),
        StatedAxioms::Available(definition) => {
            if definition.axioms.is_empty() {
                lines.push(Line::from("Inferred relationships can still be present."));
            }
            for (index, entry) in definition.axioms.iter().enumerate() {
                if index > 0 {
                    lines.push(Line::from(""));
                }
                match &entry.parsed {
                    ParsedAxiom::Parsed { axiom } => {
                        owl_node(&mut lines, definition, axiom.root(), 0);
                    }
                    ParsedAxiom::Unparsed { parse_error } => {
                        lines.push(Line::styled(
                            format!(
                                "Unparsed member {}: {}",
                                single_line(&entry.member.id),
                                single_line(parse_error)
                            ),
                            Style::default().fg(YELLOW),
                        ));
                        lines.push(Line::from(single_line(&entry.member.owl_expression)));
                    }
                }
            }
        }
    }
    lines
}

fn render_detail(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Detail;
    let block = Block::default()
        .title(" CONCEPT DETAIL ")
        .borders(Borders::ALL)
        .border_style(focused_border(focused));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let concept = match &app.current_concept {
        None => {
            let hint = Paragraph::new(app.detail_error.as_deref().unwrap_or(
                "\n  Select a concept from the results panel.\n\n  \
                 [/] to search  ·  select a hierarchy on the left to browse",
            ))
            .style(Style::default().fg(DIM))
            .wrap(Wrap { trim: false });
            frame.render_widget(hint, inner);
            return;
        }
        Some(c) => c,
    };

    let width = inner.width as usize;
    let rule = "─".repeat(width.min(60));
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            single_line(&concept.preferred_term),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(rule.clone(), Style::default().fg(DIM))),
        Line::from(""),
        Line::from(vec![
            Span::styled("SCTID:     ", Style::default().fg(DIM)),
            Span::styled(
                single_line(&concept.id),
                Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("FSN:       ", Style::default().fg(DIM)),
            Span::raw(single_line(&concept.fsn)),
        ]),
        Line::from(vec![
            Span::styled("Hierarchy: ", Style::default().fg(DIM)),
            Span::styled(
                single_line(concept.hierarchy.as_deref().unwrap_or_default()),
                Style::default().fg(YELLOW),
            ),
        ]),
        Line::from(vec![
            Span::styled("Children:  ", Style::default().fg(DIM)),
            Span::raw(concept.children_count.to_string()),
        ]),
        Line::from(vec![
            Span::styled("Subtree:   ", Style::default().fg(DIM)),
            Span::raw(
                concept
                    .descendants_count
                    .map(|n| plural_count(n, "descendant"))
                    .unwrap_or_else(|| "unavailable".to_owned()),
            ),
        ]),
    ];
    if let Some(size) = &app.size_estimate {
        lines.push(Line::from(vec![
            Span::styled("Size:      ", Style::default().fg(DIM)),
            Span::raw(format!(
                "NDJSON {}  ·  SQLite {}",
                fmt_bytes(size.ndjson_total),
                fmt_bytes(size.sqlite_total)
            )),
        ]));
    }
    lines.push(Line::from(""));
    lines.extend(owl_lines(&concept.owl, app.show_owl));
    lines.push(Line::from(""));

    if !concept.synonyms.is_empty() {
        lines.push(Line::from(Span::styled(
            "SYNONYMS",
            Style::default().fg(YELLOW).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "────────────────────",
            Style::default().fg(DIM),
        )));
        for s in &concept.synonyms {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(DIM)),
                Span::styled(single_line(s), Style::default().fg(YELLOW)),
            ]));
        }
        lines.push(Line::from(""));
    }

    if !concept.hierarchy_path.is_empty() {
        lines.push(Line::from(Span::styled(
            "HIERARCHY PATH",
            Style::default().fg(DIM).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "────────────────────",
            Style::default().fg(DIM),
        )));
        let last = concept.hierarchy_path.len() - 1;
        for (i, item) in concept.hierarchy_path.iter().enumerate() {
            let indent = "  ".repeat(i);
            let connector = if i == last { "└─ " } else { "├─ " };
            lines.push(Line::from(vec![
                Span::styled(format!("{}{}", indent, connector), Style::default().fg(DIM)),
                Span::styled(
                    single_line(item),
                    if i == last {
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(DIM)
                    },
                ),
            ]));
        }
        lines.push(Line::from(""));
    }

    if !concept.parents.is_empty() {
        lines.push(Line::from(Span::styled(
            "INFERRED PARENTS",
            Style::default().fg(DIM).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "────────────────────",
            Style::default().fg(DIM),
        )));
        for parent in &concept.parents {
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::raw(single_line(&parent.fsn)),
                Span::raw("  "),
                Span::styled(
                    format!("[{}]", single_line(&parent.id)),
                    Style::default().fg(CYAN),
                ),
            ]));
        }
        lines.push(Line::from(""));
    }

    if !concept.attributes.is_empty() {
        lines.push(Line::from(Span::styled(
            "INFERRED ATTRIBUTES",
            Style::default().fg(DIM).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "────────────────────",
            Style::default().fg(DIM),
        )));
        for (attr_name, values) in &concept.attributes {
            let label = single_line(attr_name).replace('_', " ");
            for value in values {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {}: ", label), Style::default().fg(DIM)),
                    Span::raw(single_line(&value.fsn)),
                    Span::raw("  "),
                    Span::styled(
                        format!("[{}]", single_line(&value.id)),
                        Style::default().fg(CYAN),
                    ),
                ]));
            }
        }
    }

    let para = Paragraph::new(Text::from(lines))
        .scroll((app.detail_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(para, inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{explorer::fixture, ndjson::RefsetMode};
    use ratatui::backend::TestBackend;

    fn screen(app: &mut App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(150, 55)).unwrap();
        let frame = terminal.draw(|frame| render(frame, app)).unwrap();
        frame
            .buffer
            .content()
            .chunks(150)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn stated_owl_follows_selection_and_back_without_changing_search() {
        let (_dir, db) = fixture(RefsetMode::All);
        let mut app = App::new(open_db(&db).unwrap()).unwrap();
        for ch in "/myocardial".chars() {
            handle_key(&mut app, KeyCode::Char(ch), KeyModifiers::NONE);
        }
        assert_eq!(app.search_query, "myocardial");
        assert!(!app.show_owl);
        handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        let folded = screen(&mut app);
        assert!(folded.contains("Stated OWL: 1 active axiom"));
        assert!(!folded.contains("SubClassOf"));
        handle_key(&mut app, KeyCode::Char('o'), KeyModifiers::NONE);
        let expanded = screen(&mut app);
        for expected in [
            "SubClassOf(",
            ":22298006 |Myocardial infarction|",
            ":609096000",
            ":363698007 |Finding site|",
            "INFERRED PARENTS",
            "INFERRED ATTRIBUTES",
        ] {
            assert!(expanded.contains(expected), "{expected}");
        }
        handle_key(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
        assert!(app.detail_scroll > 0);
        handle_key(&mut app, KeyCode::Home, KeyModifiers::NONE);
        assert_eq!(screen(&mut app), expanded);
        handle_key(&mut app, KeyCode::Char('o'), KeyModifiers::NONE);
        assert_eq!(screen(&mut app), folded);
        handle_key(&mut app, KeyCode::Char('o'), KeyModifiers::NONE);
        handle_key(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
        app.select_concept("73211009");
        let empty = screen(&mut app);
        assert!(empty.contains("no active axioms in this snapshot"));
        assert!(!empty.contains("SubClassOf"));
        app.select_concept("46635009");
        assert!(screen(&mut app).contains(":46635009 |Type 1 diabetes mellitus|"));
        for _ in 0..2 {
            handle_key(&mut app, KeyCode::Char('b'), KeyModifiers::NONE);
        }
        assert_eq!(screen(&mut app), expanded);
        app.select_concept("99999999");
        let missing = screen(&mut app);
        assert!(missing.contains("not found"));
        assert!(!missing.contains("SubClassOf"));
    }

    #[test]
    fn terminal_distinguishes_missing_and_unparsed_owl() {
        let (_dir, db) = fixture(RefsetMode::Simple);
        let mut app = App::new(open_db(&db).unwrap()).unwrap();
        app.select_concept("22298006");
        handle_key(&mut app, KeyCode::Char('o'), KeyModifiers::NONE);
        let unavailable = screen(&mut app);
        assert!(unavailable.contains("Stated OWL: unavailable"));
        assert!(unavailable.contains("--refsets all"));
        assert!(unavailable.contains("INFERRED ATTRIBUTES"));
        assert!(!unavailable.contains("no active axioms"));

        let (_dir, db) = fixture(RefsetMode::All);
        let writer = Connection::open(&db).unwrap();
        writer.execute(
            "UPDATE owl_expression_members SET active = 1, id = ?1, owl_expression = ?2 WHERE active = 0",
            ["invalid\nid", "Unsupported(\n\u{1b}[31m)"],
        ).unwrap();
        let mut app = App::new(open_db(&db).unwrap()).unwrap();
        app.select_concept("22298006");
        handle_key(&mut app, KeyCode::Char('o'), KeyModifiers::NONE);
        let mixed = screen(&mut app);
        assert!(mixed.contains("2 active axioms, 1 unparsed"));
        assert!(mixed.contains("SubClassOf("));
        assert!(mixed.contains("Unparsed member invalid id: OWL error"));
        assert!(mixed.contains("Unsupported(  [31m)"));
        assert!(!mixed.contains('\u{1b}'));
        writer
            .execute("DROP TABLE owl_expression_members", [])
            .unwrap();
        app.select_concept("22298006");
        let failed = screen(&mut app);
        assert!(failed.contains("Could not read the OWL data"));
        assert!(!failed.contains("SubClassOf"));
        assert!(failed.contains("INFERRED ATTRIBUTES"));
    }
}
