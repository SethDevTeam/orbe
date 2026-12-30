//! `orbe tui` — keyboard-first ratatui browser over the Orbe module contract (P2).
//!
//! Yazi-style layout: product list (fuzzy filter, batch marks) + detail preview,
//! command palette (`:`), batch stock adjust with dry-run preview and confirm,
//! and an output panel for REST command results. Talks to the same REST
//! endpoints as the UI/CLI (`ORBE_URL`, `ORBE_PASSWORD`).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{Frame, Terminal};
use serde_json::{json, Value};

use crate::cli::{exec, line_to_args, parse, request, Cmd};

#[derive(Clone, Debug, PartialEq)]
pub struct Product {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub supplier: String,
    pub stock: i64,
    pub min_stock: i64,
    pub price_cents: i64,
}

impl Product {
    fn from_json(v: &Value) -> Option<Product> {
        Some(Product {
            sku: v.get("sku")?.as_str()?.to_string(),
            name: v
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            category: v
                .get("category")
                .and_then(|x| x.as_str())
                .unwrap_or("-")
                .to_string(),
            supplier: v
                .get("supplier")
                .and_then(|x| x.as_str())
                .unwrap_or("-")
                .to_string(),
            stock: v.get("stock").and_then(|x| x.as_i64()).unwrap_or(0),
            min_stock: v.get("min_stock").and_then(|x| x.as_i64()).unwrap_or(0),
            price_cents: v.get("price_cents").and_then(|x| x.as_i64()).unwrap_or(0),
        })
    }

    pub fn low(&self) -> bool {
        self.stock <= self.min_stock
    }
}

pub fn parse_products(v: &Value) -> Vec<Product> {
    v.as_array()
        .map(|a| a.iter().filter_map(Product::from_json).collect())
        .unwrap_or_default()
}

/// Subsequence fuzzy match (case-insensitive). Higher score = better match.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !c.is_whitespace())
        .collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    let mut score = 0i32;
    let mut cursor = 0usize;
    let mut prev: Option<usize> = None;
    for qc in q {
        let mut found = None;
        for (i, &tc) in t.iter().enumerate().skip(cursor) {
            if tc == qc {
                found = Some(i);
                break;
            }
        }
        let i = found?;
        score += 10;
        if prev.is_some_and(|p| p + 1 == i) {
            score += 5; // consecutive chars
        }
        if i == 0 || !t[i - 1].is_alphanumeric() {
            score += 3; // word-start bonus (sku/word boundary)
        }
        cursor = i + 1;
        prev = Some(i);
    }
    Some(score)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Filter,
    Palette,
    AdjustKind,
    AdjustQty,
    Confirm,
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustKind {
    In,
    Out,
    Adjust,
}

impl AdjustKind {
    pub fn parse(s: &str) -> Option<AdjustKind> {
        match s.trim().to_lowercase().as_str() {
            "in" | "i" => Some(AdjustKind::In),
            "out" | "o" => Some(AdjustKind::Out),
            "adjust" | "a" | "adj" => Some(AdjustKind::Adjust),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AdjustKind::In => "in",
            AdjustKind::Out => "out",
            AdjustKind::Adjust => "adjust",
        }
    }
}

/// UI-friendly sign convention → API contract: `in` > 0, `out` < 0, `adjust` signed.
pub fn normalize_qty(kind: AdjustKind, qty: i32) -> i32 {
    match kind {
        AdjustKind::In => qty.abs(),
        AdjustKind::Out => -qty.abs(),
        AdjustKind::Adjust => qty,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub targets: Vec<String>,
    pub kind: AdjustKind,
    pub qty: i32,
}

/// Palette entries: command names parse through the same CLI parser.
pub const PALETTE: &[(&str, &str)] = &[
    ("products", "List products (GET /inventory/products)"),
    ("alerts", "Low-stock alerts"),
    ("dirty", "Dirty-data proposals"),
    ("tasks", "Assistant task queue"),
    ("context", "Capture app context"),
    (
        "adjust selection",
        "Batch stock adjust selection (dry-run → confirm)",
    ),
    ("select all", "Select all visible products"),
    ("clear selection", "Clear batch selection"),
    ("refresh", "Reload products"),
    ("quit", "Exit orbe tui"),
];

pub fn palette_matches(query: &str) -> Vec<usize> {
    let mut scored: Vec<(i32, usize)> = PALETTE
        .iter()
        .enumerate()
        .filter_map(|(i, (name, desc))| {
            fuzzy_score(query, &format!("{name} {desc}")).map(|s| (s, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, i)| i).collect()
}

pub enum Action {
    None,
    Quit,
    Refresh,
    RunCommand(Cmd),
    DryRunAdjust,
    CommitAdjust,
}

pub struct App {
    pub products: Vec<Product>,
    pub filter: String,
    pub visible: Vec<usize>,
    pub selected: usize,
    pub batch: BTreeSet<String>,
    pub mode: Mode,
    pub input: String,
    pub palette_idx: usize,
    pub output: Vec<String>,
    pub output_scroll: usize,
    pub message: String,
    pub pending: Option<Pending>,
    pub should_quit: bool,
    list_state: ListState,
}

impl App {
    pub fn new(products: Vec<Product>) -> App {
        let mut app = App {
            products,
            filter: String::new(),
            visible: Vec::new(),
            selected: 0,
            batch: BTreeSet::new(),
            mode: Mode::Normal,
            input: String::new(),
            palette_idx: 0,
            output: Vec::new(),
            output_scroll: 0,
            message: String::new(),
            pending: None,
            should_quit: false,
            list_state: ListState::default(),
        };
        app.apply_filter();
        app
    }

    pub fn apply_filter(&mut self) {
        let mut scored: Vec<(i32, usize)> = self
            .products
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let hay = format!("{} {} {} {}", p.sku, p.name, p.category, p.supplier);
                fuzzy_score(&self.filter, &hay).map(|s| (s, i))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        self.visible = scored.into_iter().map(|(_, i)| i).collect();
        if self.selected >= self.visible.len() {
            self.selected = self.visible.len().saturating_sub(1);
        }
    }

    pub fn selected_product(&self) -> Option<&Product> {
        self.visible
            .get(self.selected)
            .and_then(|&i| self.products.get(i))
    }

    fn move_sel(&mut self, delta: isize) {
        if self.visible.is_empty() {
            self.selected = 0;
            return;
        }
        let max = self.visible.len() as isize - 1;
        let next = (self.selected as isize + delta).clamp(0, max);
        self.selected = next as usize;
    }

    fn toggle_batch(&mut self) {
        if let Some(p) = self.selected_product() {
            let sku = p.sku.clone();
            if !self.batch.remove(&sku) {
                self.batch.insert(sku);
            }
        }
    }

    fn start_adjust(&mut self) -> bool {
        let targets: Vec<String> = if !self.batch.is_empty() {
            self.products
                .iter()
                .filter(|p| self.batch.contains(&p.sku))
                .map(|p| p.sku.clone())
                .collect()
        } else if let Some(p) = self.selected_product() {
            vec![p.sku.clone()]
        } else {
            Vec::new()
        };
        if targets.is_empty() {
            self.message = "nothing selected".to_string();
            return false;
        }
        self.pending = Some(Pending {
            targets,
            kind: AdjustKind::In,
            qty: 0,
        });
        self.mode = Mode::AdjustKind;
        self.input.clear();
        self.message.clear();
        true
    }
}

fn help_lines() -> Vec<String> {
    vec![
        "orbe tui — keys".to_string(),
        "j/k ↑/↓  move      g/G  top/bottom      /  fuzzy filter".to_string(),
        "space    mark item in batch (BTreeSet of skus)".to_string(),
        "a        adjust selection/current: kind in|out|adjust → qty → dry-run confirm".to_string(),
        ":        command palette (products, alerts, dirty, tasks, context, ...)".to_string(),
        "r        reload products       Esc  clear filter / close output".to_string(),
        "?        this help              q    quit".to_string(),
    ]
}

fn handle_normal(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Char('q') => {
            app.should_quit = true;
            Action::Quit
        }
        KeyCode::Char('j') | KeyCode::Down => {
            app.move_sel(1);
            Action::None
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.move_sel(-1);
            Action::None
        }
        KeyCode::Char('g') | KeyCode::Home => {
            app.selected = 0;
            Action::None
        }
        KeyCode::Char('G') | KeyCode::End => {
            app.selected = app.visible.len().saturating_sub(1);
            Action::None
        }
        KeyCode::Char(' ') => {
            app.toggle_batch();
            Action::None
        }
        KeyCode::Char('/') => {
            app.mode = Mode::Filter;
            app.input = app.filter.clone();
            Action::None
        }
        KeyCode::Char(':') => {
            app.mode = Mode::Palette;
            app.input.clear();
            app.palette_idx = 0;
            Action::None
        }
        KeyCode::Char('a') => {
            app.start_adjust();
            Action::None
        }
        KeyCode::Char('r') => Action::Refresh,
        KeyCode::Char('?') => {
            app.output = help_lines();
            app.output_scroll = 0;
            app.mode = Mode::Output;
            Action::None
        }
        KeyCode::Esc => {
            if !app.filter.is_empty() {
                app.filter.clear();
                app.apply_filter();
            }
            app.message.clear();
            Action::None
        }
        _ => Action::None,
    }
}

fn handle_filter(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => {
            app.filter.clear();
            app.input.clear();
            app.apply_filter();
            app.mode = Mode::Normal;
        }
        KeyCode::Enter => {
            app.mode = Mode::Normal;
        }
        KeyCode::Backspace => {
            app.input.pop();
            app.filter = app.input.clone();
            app.apply_filter();
        }
        KeyCode::Char(c) => {
            app.input.push(c);
            app.filter = app.input.clone();
            app.apply_filter();
        }
        _ => {}
    }
    Action::None
}

fn handle_palette(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => {
            app.input.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Up => {
            app.palette_idx = app.palette_idx.saturating_sub(1);
        }
        KeyCode::Down => {
            let max = palette_matches(&app.input).len().saturating_sub(1);
            app.palette_idx = (app.palette_idx + 1).min(max);
        }
        KeyCode::Backspace => {
            app.input.pop();
            app.palette_idx = 0;
        }
        KeyCode::Char(c) => {
            app.input.push(c);
            app.palette_idx = 0;
        }
        KeyCode::Enter => {
            let matches = palette_matches(&app.input);
            if let Some(&pidx) = matches.get(app.palette_idx) {
                let name = PALETTE[pidx].0;
                app.mode = Mode::Normal;
                app.input.clear();
                match name {
                    "quit" => {
                        app.should_quit = true;
                        return Action::Quit;
                    }
                    "refresh" => return Action::Refresh,
                    "select all" => {
                        let skus: Vec<String> = app
                            .visible
                            .iter()
                            .map(|&i| app.products[i].sku.clone())
                            .collect();
                        app.batch.extend(skus);
                    }
                    "clear selection" => app.batch.clear(),
                    "adjust selection" => {
                        app.start_adjust();
                    }
                    other => match parse(&line_to_args(other)) {
                        Ok((cmd, _)) => return Action::RunCommand(cmd),
                        Err(e) => app.message = format!("error: {e}"),
                    },
                }
            }
        }
        _ => {}
    }
    Action::None
}

fn handle_adjust(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => {
            app.pending = None;
            app.input.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Backspace => {
            app.input.pop();
        }
        KeyCode::Char(c) => app.input.push(c),
        KeyCode::Enter => match app.mode {
            Mode::AdjustKind => match AdjustKind::parse(&app.input) {
                Some(kind) => {
                    if let Some(p) = app.pending.as_mut() {
                        p.kind = kind;
                    }
                    app.input.clear();
                    app.mode = Mode::AdjustQty;
                    app.message.clear();
                }
                None => {
                    app.message = "kind must be in | out | adjust".to_string();
                    app.input.clear();
                }
            },
            Mode::AdjustQty => match app.input.trim().parse::<i32>() {
                Ok(raw) if raw != 0 => {
                    if let Some(p) = app.pending.as_mut() {
                        p.qty = normalize_qty(p.kind, raw);
                    }
                    app.input.clear();
                    app.mode = Mode::Confirm;
                    app.message = "dry-run…".to_string();
                    return Action::DryRunAdjust;
                }
                _ => {
                    app.message = "qty must be a non-zero integer".to_string();
                    app.input.clear();
                }
            },
            _ => {}
        },
        _ => {}
    }
    Action::None
}

fn handle_confirm(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => Action::CommitAdjust,
        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
            app.pending = None;
            app.output.clear();
            app.message = "cancelled".to_string();
            app.mode = Mode::Normal;
            Action::None
        }
        _ => Action::None,
    }
}

fn handle_output(app: &mut App, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {
            app.output.clear();
            app.output_scroll = 0;
            app.mode = Mode::Normal;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if app.output_scroll + 1 < app.output.len() {
                app.output_scroll += 1;
            }
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.output_scroll = app.output_scroll.saturating_sub(1);
        }
        _ => {}
    }
    Action::None
}

/// Pure key reducer — unit-testable without a terminal.
pub fn handle_key(app: &mut App, key: KeyEvent) -> Action {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char('c') = key.code {
            app.should_quit = true;
            return Action::Quit;
        }
    }
    match app.mode {
        Mode::Normal => handle_normal(app, key),
        Mode::Filter => handle_filter(app, key),
        Mode::Palette => handle_palette(app, key),
        Mode::AdjustKind | Mode::AdjustQty => handle_adjust(app, key),
        Mode::Confirm => handle_confirm(app, key),
        Mode::Output => handle_output(app, key),
    }
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn adjust_key(sku: &str, dry: bool) -> String {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let safe: String = sku
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!(
        "tui-{}-{ms:x}-{n}-{safe}-{}",
        std::process::id(),
        if dry { "dry" } else { "apply" }
    )
}

async fn post_adjust(sku: &str, kind: &str, qty: i32, dry_run: bool) -> Result<Value, String> {
    request(
        "POST",
        "/api/v1/assistant/stock-adjustments",
        Some(json!({
            "idempotency_key": adjust_key(sku, dry_run),
            "actor": "tui",
            "product_id": sku,
            "kind": kind,
            "qty": qty,
            "reason": "tui",
            "dry_run": dry_run,
        })),
    )
    .await
}

fn changes_line(v: &Value) -> String {
    let changes: Vec<String> = v["changes"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    format!(
                        "{}:{}→{}",
                        c["field"].as_str().unwrap_or("?"),
                        c["before"].as_str().unwrap_or("?"),
                        c["after"].as_str().unwrap_or("?")
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    changes.join(" ")
}

async fn load_products(app: &mut App) -> Result<(), String> {
    let v = request("GET", "/api/v1/inventory/products", None).await?;
    app.products = parse_products(&v);
    app.apply_filter();
    app.message = format!("loaded {} products", app.products.len());
    Ok(())
}

async fn dry_run(app: &mut App) {
    let Some(p) = app.pending.clone() else {
        app.mode = Mode::Normal;
        return;
    };
    let kind = p.kind.as_str();
    let mut lines = Vec::new();
    for sku in &p.targets {
        match post_adjust(sku, kind, p.qty, true).await {
            Ok(v) => lines.push(format!("{sku}  {}  {}", kind, changes_line(&v))),
            Err(e) => lines.push(format!("{sku}  error: {e}")),
        }
    }
    app.output = lines;
    app.output_scroll = 0;
    app.message = format!(
        "dry-run {}× {} {} — apply? [y/n]",
        p.targets.len(),
        kind,
        p.qty
    );
}

async fn commit_adjust(app: &mut App) {
    let Some(p) = app.pending.take() else {
        app.mode = Mode::Normal;
        return;
    };
    let kind = p.kind.as_str();
    let mut lines = Vec::new();
    let mut applied = 0usize;
    let mut ok_skus = Vec::new();
    for sku in &p.targets {
        match post_adjust(sku, kind, p.qty, false).await {
            Ok(v) => {
                applied += 1;
                ok_skus.push(sku.clone());
                lines.push(format!(
                    "{sku}  receipt={}  {}",
                    v["id"].as_str().unwrap_or("?"),
                    changes_line(&v)
                ));
            }
            Err(e) => lines.push(format!("{sku}  error: {e}")),
        }
    }
    for sku in ok_skus {
        app.batch.remove(&sku);
    }
    app.output = lines;
    app.output_scroll = 0;
    app.mode = Mode::Normal;
    match load_products(app).await {
        Ok(()) => {
            app.message = format!(
                "applied {applied}/{} adjustments ({kind} {})",
                p.targets.len(),
                p.qty
            );
        }
        Err(e) => app.message = format!("applied {applied}, reload failed: {e}"),
    }
}

async fn perform(app: &mut App, action: Action) {
    match action {
        Action::None | Action::Quit => {}
        Action::Refresh => {
            if let Err(e) = load_products(app).await {
                app.message = format!("refresh error: {e}");
            }
        }
        Action::RunCommand(cmd) => match exec(&cmd, false).await {
            Ok(out) => {
                app.output = out.lines().map(String::from).collect();
                app.output_scroll = 0;
                app.mode = Mode::Output;
                app.message = String::new();
            }
            Err(e) => app.message = format!("error: {e}"),
        },
        Action::DryRunAdjust => dry_run(app).await,
        Action::CommitAdjust => commit_adjust(app).await,
    }
}

/// Centavos → Colombian peso display (`350000` → `$3.500`).
pub fn format_price(cents: i64) -> String {
    let neg = cents < 0;
    let pesos = (cents.unsigned_abs() + 50) / 100;
    let digits = pesos.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(c);
    }
    format!("{}${grouped}", if neg { "-" } else { "" })
}

fn stock_bar(stock: i64, min_stock: i64) -> String {
    let cap = (min_stock.max(1) * 2) as f64;
    let ratio = (stock.max(0) as f64 / cap).clamp(0.0, 1.0);
    let filled = (ratio * 12.0).round() as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(12 - filled))
}

fn status_line(app: &App) -> Line<'static> {
    let (msg, style) = if !app.message.is_empty() {
        (app.message.clone(), Style::default().fg(Color::Yellow))
    } else {
        (String::new(), Style::default())
    };
    let hint = match app.mode {
        Mode::Normal => {
            "j/k move · space select · a adjust · : palette · / filter · r reload · q quit"
        }
        Mode::Filter => "type to fuzzy-filter · Enter apply · Esc clear",
        Mode::Palette => "type to filter commands · ↑/↓ select · Enter run · Esc cancel",
        Mode::AdjustKind => "kind: in | out | adjust · Enter next · Esc cancel",
        Mode::AdjustQty => "quantity (non-zero integer) · Enter dry-run · Esc cancel",
        Mode::Confirm => "y/Enter apply · n/Esc cancel",
        Mode::Output => "Esc close · j/k scroll",
    };
    if msg.is_empty() {
        Line::from(Span::styled(
            hint.to_string(),
            Style::default().fg(Color::DarkGray),
        ))
    } else {
        Line::from(vec![
            Span::styled(format!("{msg}  "), style),
            Span::styled(hint.to_string(), Style::default().fg(Color::DarkGray)),
        ])
    }
}

fn draw_list(f: &mut Frame, area: Rect, app: &mut App) {
    let items: Vec<ListItem> = app
        .visible
        .iter()
        .map(|&idx| {
            let p = &app.products[idx];
            let mark = if app.batch.contains(&p.sku) {
                "[x]"
            } else {
                "[ ]"
            };
            let flag = if p.low() { "!" } else { " " };
            let style = if p.low() {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            let line = format!(
                "{mark}{flag} {:<6} {:<24} {:>5}/{:<4} {:>9}",
                p.sku,
                truncate(&p.name, 24),
                p.stock,
                p.min_stock,
                format_price(p.price_cents)
            );
            ListItem::new(Line::from(Span::styled(line, style)))
        })
        .collect();
    app.list_state.select(if app.visible.is_empty() {
        None
    } else {
        Some(app.selected)
    });
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Products · {} ", app.visible.len())),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, area, &mut app.list_state);
}

fn draw_preview(f: &mut Frame, area: Rect, app: &App) {
    let lines: Vec<Line> = match app.selected_product() {
        None => vec![Line::from("No product selected")],
        Some(p) => {
            let status = if p.low() { "LOW STOCK" } else { "ok" };
            let status_style = if p.low() {
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Green)
            };
            vec![
                Line::from(vec![
                    Span::styled(
                        p.sku.clone(),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(format!("  {}", p.name)),
                ]),
                Line::from(""),
                Line::from(format!("category  {}", p.category)),
                Line::from(format!("supplier  {}", p.supplier)),
                Line::from(format!("price     {}", format_price(p.price_cents))),
                Line::from(format!("stock     {} (min {})", p.stock, p.min_stock)),
                Line::from(vec![
                    Span::raw("status    "),
                    Span::styled(status.to_string(), status_style),
                ]),
                Line::from(format!("          {}", stock_bar(p.stock, p.min_stock))),
                Line::from(""),
                Line::from(format!(
                    "batch     {} selected{}",
                    app.batch.len(),
                    if app.batch.contains(&p.sku) {
                        " · this one marked"
                    } else {
                        ""
                    }
                )),
            ]
        }
    };
    let block = Block::default().borders(Borders::ALL).title(" Preview ");
    let para = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    f.render_widget(para, area);
}

fn draw_output(f: &mut Frame, area: Rect, app: &App, focused: bool) {
    let title = if focused {
        " Output · Esc close "
    } else {
        " Output "
    };
    let lines: Vec<Line> = app
        .output
        .iter()
        .skip(app.output_scroll)
        .map(|l| Line::from(l.clone()))
        .collect();
    let block = Block::default().borders(Borders::ALL).title(title);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_palette(f: &mut Frame, area: Rect, app: &App) {
    let matches = palette_matches(&app.input);
    let w = area.width.saturating_sub(8).clamp(30, 76);
    let h = ((matches.len() as u16) + 3)
        .min(area.height.saturating_sub(2))
        .max(3);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let rect = Rect::new(x, y, w, h);
    f.render_widget(Clear, rect);
    let items: Vec<ListItem> = matches
        .iter()
        .map(|&i| {
            let (name, desc) = PALETTE[i];
            ListItem::new(Line::from(vec![
                Span::styled(format!("{name:<18}"), Style::default().fg(Color::Cyan)),
                Span::styled(desc.to_string(), Style::default().fg(Color::Gray)),
            ]))
        })
        .collect();
    let mut state = ListState::default();
    state.select(if items.is_empty() {
        None
    } else {
        Some(app.palette_idx.min(items.len() - 1))
    });
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Palette · {} ", app.input)),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, rect, &mut state);
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

fn prompt_line(app: &App) -> Option<String> {
    match app.mode {
        Mode::Filter => Some(format!("/ {}", app.input)),
        Mode::AdjustKind => Some(format!(
            "kind [{} target(s)] > {}",
            app.pending.as_ref().map(|p| p.targets.len()).unwrap_or(0),
            app.input
        )),
        Mode::AdjustQty => Some(format!(
            "qty {} for {} target(s) > {}",
            app.pending.as_ref().map(|p| p.kind.as_str()).unwrap_or("?"),
            app.pending.as_ref().map(|p| p.targets.len()).unwrap_or(0),
            app.input
        )),
        Mode::Palette => Some(format!("palette > {}", app.input)),
        _ => None,
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .split(area);

    let header = Line::from(vec![
        Span::styled(
            "orbe tui",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  {} products · {} visible · {} marked",
            app.products.len(),
            app.visible.len(),
            app.batch.len()
        )),
        if app.filter.is_empty() {
            Span::raw("")
        } else {
            Span::styled(
                format!("  filter: {}", app.filter),
                Style::default().fg(Color::Magenta),
            )
        },
    ]);
    f.render_widget(Paragraph::new(header), chunks[0]);

    if app.mode == Mode::Output {
        draw_output(f, chunks[1], app, true);
    } else {
        let (main, out_area) = if app.output.is_empty() {
            (chunks[1], None)
        } else {
            let vs = Layout::vertical([Constraint::Min(3), Constraint::Length(8)]).split(chunks[1]);
            (vs[0], Some(vs[1]))
        };
        if main.width >= 70 {
            let hs = Layout::horizontal([Constraint::Percentage(48), Constraint::Percentage(52)])
                .split(main);
            draw_list(f, hs[0], app);
            draw_preview(f, hs[1], app);
        } else {
            draw_list(f, main, app);
        }
        if let Some(a) = out_area {
            draw_output(f, a, app, false);
        }
    }

    if app.mode == Mode::Palette {
        draw_palette(f, area, app);
    }

    let status_area = chunks[2];
    if let Some(p) = prompt_line(app) {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                p,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))),
            status_area,
        );
    } else {
        f.render_widget(Paragraph::new(status_line(app)), status_area);
    }
}

async fn event_loop(
    terminal: &mut Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> Result<(), String> {
    loop {
        terminal.draw(|f| draw(f, app)).map_err(|e| e.to_string())?;
        if app.should_quit {
            break;
        }
        if !event::poll(Duration::from_millis(100)).map_err(|e| e.to_string())? {
            continue;
        }
        match event::read().map_err(|e| e.to_string())? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                let action = handle_key(app, key);
                perform(app, action).await;
            }
            _ => {}
        }
    }
    Ok(())
}

pub async fn run() -> Result<(), String> {
    let v = request("GET", "/api/v1/inventory/products", None)
        .await
        .map_err(|e| format!("cannot load products: {e}"))?;
    let mut app = App::new(parse_products(&v));
    let mut terminal = ratatui::init();
    let res = event_loop(&mut terminal, &mut app).await;
    ratatui::restore();
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn sample_products() -> Vec<Product> {
        serde_json::from_str::<Value>(
            r#"[
            {"sku":"A001","name":"Coca-Cola 350ml","price_cents":350000,"stock":48,"min_stock":12,"category":"bebidas","supplier":"bebidas-colombia"},
            {"sku":"A005","name":"Jabon Rey 300g","price_cents":190000,"stock":6,"min_stock":8,"category":"aseo","supplier":null},
            {"sku":"A004","name":"Arroz Diana 1kg","price_cents":420000,"stock":60,"min_stock":15}
        ]"#,
        )
        .map(|v| parse_products(&v))
        .unwrap()
    }

    #[test]
    fn parses_products_and_optional_fields() {
        let ps = sample_products();
        assert_eq!(ps.len(), 3);
        assert_eq!(ps[0].sku, "A001");
        assert_eq!(ps[0].stock, 48);
        assert_eq!(ps[0].category, "bebidas");
        assert_eq!(ps[1].supplier, "-");
        assert!(ps[1].low());
        assert!(!ps[0].low());
        assert_eq!(ps[2].category, "-");
    }

    #[test]
    fn fuzzy_score_matches_subsequences_case_insensitively() {
        assert!(fuzzy_score("", "anything").is_some());
        assert!(fuzzy_score("coca", "Coca-Cola 350ml").is_some());
        assert!(fuzzy_score("CC35", "Coca-Cola 350ml").is_some());
        assert!(fuzzy_score("ll", "Coca-Cola 350ml").is_some());
        assert!(fuzzy_score("xyz", "Coca-Cola 350ml").is_none());
        // sku/word-start match beats a scattered later match
        let a = fuzzy_score("a0", "A001 Coca-Cola").unwrap();
        let b = fuzzy_score("a0", "Coca-Cola 350ml").unwrap();
        assert!(a > b);
    }

    #[test]
    fn filter_sorts_by_score_and_keeps_selection_valid() {
        let mut app = App::new(sample_products());
        app.selected = 2;
        app.filter = "jabon".to_string();
        app.apply_filter();
        assert_eq!(app.visible.len(), 1);
        assert_eq!(app.products[app.visible[0]].sku, "A005");
        assert_eq!(app.selected, 0);

        app.filter = "zzz".to_string();
        app.apply_filter();
        assert!(app.visible.is_empty());
        assert_eq!(app.selected, 0);
        assert!(app.selected_product().is_none());
    }

    #[test]
    fn normal_keys_navigate_and_toggle_batch() {
        let mut app = App::new(sample_products());
        assert!(matches!(
            handle_key(&mut app, key(KeyCode::Char('j'))),
            Action::None
        ));
        assert_eq!(app.selected, 1);
        handle_key(&mut app, key(KeyCode::Char(' ')));
        assert!(app.batch.contains("A005"));
        handle_key(&mut app, key(KeyCode::Char(' ')));
        assert!(!app.batch.contains("A005"));
        handle_key(&mut app, key(KeyCode::Char('G')));
        assert_eq!(app.selected, 2);
        handle_key(&mut app, key(KeyCode::Char('g')));
        assert_eq!(app.selected, 0);
        let a = handle_key(&mut app, key(KeyCode::Char('q')));
        assert!(matches!(a, Action::Quit));
        assert!(app.should_quit);
    }

    #[test]
    fn filter_mode_live_filters_and_esc_clears() {
        let mut app = App::new(sample_products());
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert_eq!(app.mode, Mode::Filter);
        for c in "arroz".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        assert_eq!(app.filter, "arroz");
        assert_eq!(app.visible.len(), 1);
        assert_eq!(app.products[app.visible[0]].sku, "A004");
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.filter, "arroz");
        handle_key(&mut app, key(KeyCode::Esc));
        assert!(app.filter.is_empty());
        assert_eq!(app.visible.len(), 3);
    }

    #[test]
    fn adjust_flow_normalizes_qty_and_awaits_confirm() {
        assert_eq!(normalize_qty(AdjustKind::In, -4), 4);
        assert_eq!(normalize_qty(AdjustKind::Out, 5), -5);
        assert_eq!(normalize_qty(AdjustKind::Adjust, -2), -2);
        assert_eq!(AdjustKind::parse("i"), Some(AdjustKind::In));
        assert_eq!(AdjustKind::parse("OUT"), Some(AdjustKind::Out));
        assert_eq!(AdjustKind::parse("adjust"), Some(AdjustKind::Adjust));
        assert_eq!(AdjustKind::parse("nope"), None);

        let mut app = App::new(sample_products());
        handle_key(&mut app, key(KeyCode::Char(' '))); // mark A001
        handle_key(&mut app, key(KeyCode::Char('a')));
        assert_eq!(app.mode, Mode::AdjustKind);
        for c in "out".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::AdjustQty);
        handle_key(&mut app, key(KeyCode::Char('3')));
        let action = handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(action, Action::DryRunAdjust));
        assert_eq!(app.mode, Mode::Confirm);
        let p = app.pending.as_ref().unwrap();
        assert_eq!(p.targets, vec!["A001".to_string()]);
        assert_eq!(p.kind, AdjustKind::Out);
        assert_eq!(p.qty, -3);

        assert!(matches!(
            handle_key(&mut app, key(KeyCode::Char('n'))),
            Action::None
        ));
        assert!(app.pending.is_none());
        assert_eq!(app.mode, Mode::Normal);

        // bad kind and bad qty keep you in the dialogs
        handle_key(&mut app, key(KeyCode::Char('a')));
        for c in "xyz".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::AdjustKind);
        assert!(app.message.contains("kind"));
        for c in "in".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        handle_key(&mut app, key(KeyCode::Char('0')));
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::AdjustQty);
        assert!(app.message.contains("qty"));
    }

    #[test]
    fn confirm_y_returns_commit_action() {
        let mut app = App::new(sample_products());
        handle_key(&mut app, key(KeyCode::Char('a')));
        handle_key(&mut app, key(KeyCode::Enter)); // default input empty -> invalid, stay
        assert_eq!(app.mode, Mode::AdjustKind);
        for c in "in".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        handle_key(&mut app, key(KeyCode::Char('2')));
        handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(
            handle_key(&mut app, key(KeyCode::Char('y'))),
            Action::CommitAdjust
        ));
    }

    #[test]
    fn palette_filters_and_runs_commands() {
        let mut app = App::new(sample_products());
        handle_key(&mut app, key(KeyCode::Char(':')));
        assert_eq!(app.mode, Mode::Palette);
        for c in "dirty".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        let action = handle_key(&mut app, key(KeyCode::Enter));
        assert!(matches!(action, Action::RunCommand(Cmd::Dirty)));

        // select all / clear selection mutate batch
        handle_key(&mut app, key(KeyCode::Char(':')));
        for c in "select all".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.batch.len(), 3);
        handle_key(&mut app, key(KeyCode::Char(':')));
        for c in "clear selection".chars() {
            handle_key(&mut app, key(KeyCode::Char(c)));
        }
        handle_key(&mut app, key(KeyCode::Enter));
        assert!(app.batch.is_empty());
    }

    #[test]
    fn works_without_network_via_testbackend() {
        let mut app = App::new(sample_products());
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let completed = terminal.draw(|f| draw(f, &mut app)).unwrap();
        let text: String = completed
            .buffer
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("orbe tui"));
        assert!(text.contains("Products"));
        assert!(text.contains("Coca-Cola"));
        assert!(text.contains("Preview"));

        // palette overlay must render too
        handle_key(&mut app, key(KeyCode::Char(':')));
        let completed = terminal.draw(|f| draw(f, &mut app)).unwrap();
        let text: String = completed
            .buffer
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("Palette"));
        assert!(text.contains("products"));
    }

    #[test]
    fn formats_prices_and_stock_bars() {
        assert_eq!(format_price(350000), "$3.500");
        assert_eq!(format_price(0), "$0");
        assert_eq!(format_price(123456), "$1.235");
        assert_eq!(format_price(-100), "-$1");
        assert_eq!(stock_bar(48, 12).chars().count(), 12);
        assert_eq!(stock_bar(0, 12), "░░░░░░░░░░░░");
        assert_eq!(stock_bar(100, 12), "████████████");
    }

    #[test]
    fn truncates_long_names() {
        assert_eq!(truncate("short", 10), "short");
        let t = truncate("a very long product name indeed", 10);
        assert_eq!(t.chars().count(), 10);
        assert!(t.ends_with('…'));
    }
}
