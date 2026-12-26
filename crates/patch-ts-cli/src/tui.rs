use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::{Backend, CrosstermBackend, TestBackend},
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use std::io::{self, IsTerminal};
use std::panic;
use tree_sitter::{Node, Parser};

// Walk the entire AST, collecting highlighted spans for leaf tokens.
///
/// # Errors
///
/// Returns an error if the operation fails.
pub fn highlight(code: &str, lang: &str) -> Result<Vec<(String, Style)>> {
    let mut parser = Parser::new();
    let (language, _is_tsx) = match lang {
        "rust" => (tree_sitter_rust::LANGUAGE.into(), false),
        "typescript" | "tsx" => (
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            lang == "tsx",
        ),
        "javascript" | "jsx" => (tree_sitter_javascript::LANGUAGE.into(), lang == "jsx"),
        "python" => (tree_sitter_python::LANGUAGE.into(), false),
        "go" => (tree_sitter_go::LANGUAGE.into(), false),
        "ruby" => (tree_sitter_ruby::LANGUAGE.into(), false),
        "php" => (tree_sitter_php::LANGUAGE_PHP.into(), false),
        "html" => (tree_sitter_html::LANGUAGE.into(), false),
        "xml" => (tree_sitter_xml::LANGUAGE_XML.into(), false),
        "c" => (tree_sitter_c::LANGUAGE.into(), false),
        "cpp" => (tree_sitter_cpp::LANGUAGE.into(), false),
        "java" => (tree_sitter_java::LANGUAGE.into(), false),
        "csharp" => (tree_sitter_c_sharp::LANGUAGE.into(), false),
        "swift" => (tree_sitter_swift::LANGUAGE.into(), false),
        "scala" => (tree_sitter_scala::LANGUAGE.into(), false),
        "zig" => (tree_sitter_zig::LANGUAGE.into(), false),
        _ => anyhow::bail!("Unsupported language: {lang}"),
    };
    parser.set_language(&language)?;
    let tree = parser
        .parse(code, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse code"))?;
    let root = tree.root_node();
    let mut spans = Vec::new();
    collect_styled_spans(&root, code, &mut spans);
    Ok(spans)
}

fn collect_styled_spans(node: &Node, source: &str, spans: &mut Vec<(String, Style)>) {
    let child_count = node.child_count();
    if child_count == 0 {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("");
        let kind = node.kind();
        let style = if kind == "comment" || kind == "line_comment" || kind == "block_comment" {
            Style::default().fg(Color::Gray)
        } else if kind == "string_literal"
            || kind == "raw_string_literal"
            || kind == "character_literal"
        {
            Style::default().fg(Color::Green)
        } else if kind == "number_literal" || kind == "integer_literal" || kind == "float_literal" {
            Style::default().fg(Color::Cyan)
        } else if kind == "primitive_type" || kind == "type_identifier" || kind == "builtin_type" {
            Style::default().fg(Color::Blue)
        } else if [
            "fn",
            "let",
            "if",
            "else",
            "match",
            "return",
            "while",
            "for",
            "in",
            "struct",
            "enum",
            "impl",
            "pub",
            "use",
            "mod",
            "as",
            "type",
            "static",
            "const",
            "move",
            "unsafe",
            "extern",
            "crate",
            "class",
            "function",
            "var",
            "val",
            "def",
            "class",
            "public",
            "private",
            "protected",
            "import",
            "package",
            "func",
            "mut",
        ]
        .contains(&kind)
        {
            Style::default().fg(Color::Magenta)
        } else if kind == "macro_invocation" || kind == "attribute" || kind == "inner_attribute" {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        if !text.is_empty() {
            spans.push((text.to_string(), style));
        }
    } else {
        for i in 0..child_count {
            if let Some(child) = node.child(i) {
                collect_styled_spans(&child, source, spans);
            }
        }
    }
}

#[derive(PartialEq)]
pub enum ViewMode {
    Stacked,
    SideBySide,
}

/// Line sets (0-based) that the diff panels highlight as semantic changes
/// (docs/patch-ts-v1.10.0.md §3.2: "in the diff panel, highlights only
/// semantic changes").
#[derive(Debug, Default)]
pub struct SemanticHighlights {
    pub original: std::collections::HashSet<usize>,
    pub patched: std::collections::HashSet<usize>,
}

/// Compute which lines of the original and patched panels carry semantic
/// changes according to [`patch_ts_core::semdiff::compute_semantic_diff`]: entities
/// that were added, removed or whose text actually changed. A pure
/// formatting shift (the entity text is identical) never highlights.
///
/// Unsupported languages or parse failures simply produce empty sets; the
/// panels keep working without highlighting.
#[must_use]
pub fn semantic_highlight_lines(original: &str, patched: &str, lang: &str) -> SemanticHighlights {
    let mut out = SemanticHighlights::default();
    let changes = patch_ts_core::semdiff::compute_semantic_diff(original, patched, lang);
    for change in changes {
        use patch_ts_core::semdiff::ChangeType;
        match change.change_type {
            ChangeType::Added => {
                mark_line_span(
                    &mut out.patched,
                    patched,
                    change.entity.start_byte,
                    change.entity.end_byte,
                );
            }
            ChangeType::Removed => {
                // For a removal the change carries the old entity itself; its
                // byte range indexes into the original content.
                mark_line_span(
                    &mut out.original,
                    original,
                    change.entity.start_byte,
                    change.entity.end_byte,
                );
            }
            ChangeType::Modified | ChangeType::Moved => {
                if let Some(old) = &change.old_entity {
                    mark_line_span(&mut out.original, original, old.start_byte, old.end_byte);
                }
                mark_line_span(
                    &mut out.patched,
                    patched,
                    change.entity.start_byte,
                    change.entity.end_byte,
                );
            }
        }
    }
    out
}

/// Record the 0-based line span covered by a byte range in `source`.
fn mark_line_span(
    set: &mut std::collections::HashSet<usize>,
    source: &str,
    start_byte: usize,
    end_byte: usize,
) {
    let Some(before) = source.get(..start_byte) else {
        return;
    };
    let start_line = before.bytes().filter(|&b| b == b'\n').count();
    let mut end_line = start_line;
    let Some(span) = source.get(start_byte..end_byte) else {
        return;
    };
    for &b in span.as_bytes() {
        if b == b'\n' {
            end_line += 1;
        }
    }
    // A trailing newline belongs to the entity's last line, not a new one.
    if span.as_bytes().last() == Some(&b'\n') {
        end_line = end_line.saturating_sub(1);
    }
    for line in start_line..=end_line {
        set.insert(line);
    }
}

pub struct TuiApp {
    pub original_content: String,
    pub new_content: String,
    /// Language identifier ("rs", "ts", ...) used for the semantic
    /// highlights; extension-style code as used by `semdiff`.
    pub lang: String,
    /// Lines highlighted as semantic changes in each panel
    /// (docs/patch-ts-v1.10.0.md §3.2).
    pub semantic: SemanticHighlights,
    pub view_mode: ViewMode,
    /// Shared vertical scroll offset of the side-by-side panes
    /// (docs/patch-ts-v1.11.0.md §4.3: "Scrolling is synchronised").
    pub scroll_offset: u16,
    /// Aligned old→new line pairs feeding the side-by-side panes
    /// (docs/patch-ts-v1.11.0.md §4.3).
    pub aligned: Vec<crate::diff_view::LinePair>,
    pub editing: bool,
    pub accepted: bool,
    pub entities: Vec<String>,
    pub current_entity: usize,
    pub comments: Vec<String>,
    pub collecting_comment: bool,
    pub current_comment: String,
}

impl TuiApp {
    #[must_use]
    pub fn new(original: String, patched: String, lang: &str) -> Self {
        let semantic = semantic_highlight_lines(&original, &patched, lang);
        let aligned = crate::diff_view::aligned_line_pairs(&original, &patched);
        Self {
            original_content: original,
            new_content: patched,
            lang: lang.to_string(),
            semantic,
            view_mode: ViewMode::Stacked,
            scroll_offset: 0,
            aligned,
            editing: false,
            accepted: false,
            entities: vec!["(no entities)".to_string()],
            current_entity: 0,
            comments: Vec::new(),
            collecting_comment: false,
            current_comment: String::new(),
        }
    }

    /// Render one frame of the diff UI into an in-memory buffer, without a
    /// terminal. This is the headless twin of [`TuiApp::run`] used by tests
    /// and previews; it goes through the exact same widget render path.
    ///
    /// # Errors
    ///
    /// Returns an error if the frame cannot be drawn into the buffer.
    pub fn render_preview(&mut self, width: u16, height: u16) -> Result<Buffer> {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend)?;
        terminal.draw(|f| self.ui(f))?;
        Ok(terminal.backend().buffer().clone())
    }

    /// Build the styled lines for one diff panel: lines that carry a
    /// semantic change are highlighted (docs/patch-ts-v1.10.0.md §3.2),
    /// everything else stays plain.
    fn panel_lines(
        content: &str,
        highlighted: &std::collections::HashSet<usize>,
    ) -> Vec<Line<'static>> {
        content
            .lines()
            .enumerate()
            .map(|(idx, line)| {
                let style = if highlighted.contains(&idx) {
                    // Background highlight: yellow is reserved for semantic
                    // change rows and is never used by the other UI chrome.
                    Style::default()
                        .bg(Color::Yellow)
                        .fg(Color::Black)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                Line::from(Span::styled(line.to_string(), style))
            })
            .collect()
    }

    /// The one-line legend explaining the semantic highlight, shown in the
    /// help bar of both view modes. Deliberately not yellow: yellow is
    /// reserved for semantic change rows in the panels.
    fn semantic_legend() -> Line<'static> {
        Line::from(Span::styled(
            "Yellow rows mark semantic (entity-level) changes",
            Style::default().fg(Color::Gray),
        ))
    }

    /// Build the aligned side-by-side rows (docs/patch-ts-v1.11.0.md §4.3):
    /// both panes carry line numbers, changed lines are vertically aligned by
    /// [`crate::diff_view::aligned_line_pairs`], modified rows get word-level
    /// highlights inside the line and pure additions/removals keep the
    /// semantic yellow row highlight.
    fn side_by_side_lines(&self) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
        use crate::diff_view::PairKind;
        use crate::word_diff::{ChangeType, word_diff};
        let semantic_row = || Style::default().bg(Color::Yellow).fg(Color::Black);
        let mut left = Vec::new();
        let mut right = Vec::new();
        for pair in &self.aligned {
            match pair.kind {
                PairKind::Context => {
                    let (num, text) = pair.old.as_ref().expect("context row has old text");
                    let (rnum, rtext) = pair.new.as_ref().expect("context row has new text");
                    left.push(Self::numbered_row(*num, text, Style::default()));
                    right.push(Self::numbered_row(*rnum, rtext, Style::default()));
                }
                PairKind::Removed => {
                    let (num, text) = pair.old.as_ref().expect("removed row has old text");
                    left.push(Self::numbered_row(*num, text, semantic_row()));
                    right.push(Self::blank_row());
                }
                PairKind::Added => {
                    let (rnum, rtext) = pair.new.as_ref().expect("added row has new text");
                    left.push(Self::blank_row());
                    right.push(Self::numbered_row(*rnum, rtext, semantic_row()));
                }
                PairKind::Modified => {
                    let (num, text) = pair.old.as_ref().expect("modified row has old text");
                    let (rnum, rtext) = pair.new.as_ref().expect("modified row has new text");
                    let (old_words, new_words) = word_diff(text, rtext);
                    left.push(Self::word_row(
                        *num,
                        &old_words,
                        ChangeType::Removed,
                        Color::Red,
                    ));
                    right.push(Self::word_row(
                        *rnum,
                        &new_words,
                        ChangeType::Added,
                        Color::Green,
                    ));
                }
            }
        }
        (left, right)
    }

    /// One pane row: right-aligned 1-based line number, divider and styled
    /// text.
    fn numbered_row(num: usize, text: &str, style: Style) -> Line<'static> {
        Line::from(vec![
            Span::styled(
                format!("{:>4} \u{2502} ", num + 1),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(text.to_string(), style),
        ])
    }

    /// Filler row keeping the opposite pane vertically aligned.
    fn blank_row() -> Line<'static> {
        Line::from(Span::styled(
            format!("{:>4} \u{2502} ", ""),
            Style::default().fg(Color::DarkGray),
        ))
    }
    /// One pane row with word-level highlights: words whose change type
    /// matches `mark` get the `mark_colour` background (§4.3 "Word-level
    /// highlights appear within each line").
    fn word_row(
        num: usize,
        words: &[crate::word_diff::WordChange],
        mark: crate::word_diff::ChangeType,
        mark_colour: Color,
    ) -> Line<'static> {
        let mut spans = vec![Span::styled(
            format!("{:>4} \u{2502} ", num + 1),
            Style::default().fg(Color::DarkGray),
        )];
        for change in words {
            let style = if change.change_type == mark {
                Style::default().bg(mark_colour).fg(Color::Black)
            } else {
                Style::default()
            };
            spans.push(Span::styled(change.text.clone(), style));
        }
        Line::from(spans)
    }

    fn draw_side_by_side(&self, f: &mut Frame) {
        let area = f.area();
        let vert = Layout::default()
            .direction(Direction::Vertical)
            .margin(0)
            .constraints([Constraint::Min(3), Constraint::Length(4)])
            .split(area);
        let top = vert[0];
        let bottom = vert[1];

        let horiz = Layout::default()
            .direction(Direction::Horizontal)
            .margin(0)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(top);

        let (left_lines, right_lines) = self.side_by_side_lines();
        let left_block = Block::default()
            .borders(Borders::ALL)
            .title(" Original ")
            .title_alignment(Alignment::Center);
        let left = Paragraph::new(left_lines)
            .block(left_block)
            .wrap(Wrap { trim: true })
            .scroll((self.scroll_offset, 0));
        f.render_widget(left, horiz[0]);

        let right_block = Block::default()
            .borders(Borders::ALL)
            .title(" Patched ")
            .title_alignment(Alignment::Center);
        let right = Paragraph::new(right_lines)
            .block(right_block)
            .wrap(Wrap { trim: true })
            .scroll((self.scroll_offset, 0));
        f.render_widget(right, horiz[1]);

        let help = Paragraph::new(vec![
            Line::from(vec![
                Span::styled(
                    " [S] Stacked ",
                    Style::default()
                        .fg(Color::Magenta)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    " [\u{2191}/\u{2193}] Scroll (synced) ",
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                "Yellow rows mark added/removed entities; red/green word backgrounds mark changed tokens",
                Style::default().fg(Color::Gray),
            )),
        ])
        .block(Block::default().borders(Borders::ALL))
        .alignment(Alignment::Center);
        f.render_widget(help, bottom);
    }
}

///
/// # Errors
///
/// Returns an error if the content cannot be generated from the input.
pub fn show_diff(original: &str, patched: &str, lang: &str) -> Result<bool> {
    let mut app = TuiApp::new(original.to_string(), patched.to_string(), lang);
    app.run()
}

/// Interactive TTY review for a proposed patch (docs/patch-ts-v1.2.0.md BRS
/// UC-1). Guarded so non-interactive callers get a clear error instead of raw
/// terminal failures. `lang` is the extension-style language code ("rs",
/// "ts", ...) used for the semantic diff highlights.
///
/// # Errors
///
/// Returns an error when stdout is not an interactive terminal or the review
/// cannot run.
pub fn interactive_review(original: &str, patched: &str, lang: &str) -> Result<bool> {
    if !io::stdout().is_terminal() {
        anyhow::bail!(
            "--tui requires an interactive terminal; re-run patch-ts in a TTY \
             or drop the --tui flag"
        );
    }
    show_diff(original, patched, lang)
}

impl TuiApp {
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn run(&mut self) -> Result<bool> {
        let hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
            hook(info);
        }));
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        let res = self.run_app(&mut terminal);
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()?;
        res?;
        Ok(self.accepted)
    }

    fn run_app<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        loop {
            terminal.draw(|f| self.ui(f))?;
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                if self.collecting_comment {
                    match key.code {
                        KeyCode::Enter => {
                            self.comments.push(self.current_comment.clone());
                            self.current_comment.clear();
                            self.collecting_comment = false;
                        }
                        KeyCode::Esc => {
                            self.current_comment.clear();
                            self.collecting_comment = false;
                        }
                        KeyCode::Char(c) => {
                            self.current_comment.push(c);
                        }
                        KeyCode::Backspace => {
                            self.current_comment.pop();
                        }
                        _ => {}
                    }
                    continue;
                }
                match key.code {
                    KeyCode::Down if self.view_mode == ViewMode::SideBySide => {
                        // docs/patch-ts-v1.11.0.md §4.3: one shared offset for
                        // both panes keeps scrolling synchronised.
                        self.scroll_offset = self.scroll_offset.saturating_add(1);
                    }
                    KeyCode::Up if self.view_mode == ViewMode::SideBySide => {
                        self.scroll_offset = self.scroll_offset.saturating_sub(1);
                    }
                    KeyCode::Char('s' | 'S') => {
                        self.view_mode = if self.view_mode == ViewMode::Stacked {
                            ViewMode::SideBySide
                        } else {
                            ViewMode::Stacked
                        };
                    }
                    KeyCode::Char('y' | 'Y') => {
                        if self.editing {
                            self.editing = false;
                        } else {
                            self.accepted = true;
                            return Ok(());
                        }
                    }
                    KeyCode::Char('n' | 'N') | KeyCode::Esc => {
                        if self.editing {
                            self.editing = false;
                        } else {
                            self.accepted = false;
                            return Ok(());
                        }
                    }
                    KeyCode::Char('e' | 'E') => {
                        self.editing = !self.editing;
                    }
                    KeyCode::Char('c' | 'C') => {
                        self.collecting_comment = true;
                        self.current_comment.clear();
                    }
                    _ => {}
                }
            }
        }
    }

    fn ui(&self, f: &mut Frame) {
        if self.view_mode == ViewMode::SideBySide {
            self.draw_side_by_side(f);
            return;
        }
        let area = f.area();
        let vert = Layout::default()
            .direction(Direction::Vertical)
            .margin(0)
            .constraints([Constraint::Min(3), Constraint::Length(4)])
            .split(area);
        let top = vert[0];
        let bottom = vert[1];

        let horiz = Layout::default()
            .direction(Direction::Horizontal)
            .margin(0)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(top);

        let left_block = Block::default()
            .borders(Borders::ALL)
            .title(" Original ")
            .title_alignment(Alignment::Center);
        let left = Paragraph::new(Self::panel_lines(
            &self.original_content,
            &self.semantic.original,
        ))
        .block(left_block)
        .wrap(Wrap { trim: true });
        f.render_widget(left, horiz[0]);

        let right_title = if self.collecting_comment {
            " Comment (Enter to save, Esc to cancel) "
        } else if self.editing {
            " Editing (e to toggle) "
        } else {
            " Patched "
        };
        let right_block = Block::default()
            .borders(Borders::ALL)
            .title(right_title)
            .title_alignment(Alignment::Center);
        let right = Paragraph::new(Self::panel_lines(&self.new_content, &self.semantic.patched))
            .block(right_block)
            .wrap(Wrap { trim: true });
        f.render_widget(right, horiz[1]);

        let help_first = Line::from(vec![
            Span::styled(
                " [Y] Accept ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [N] Reject ",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [E] Edit  ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [C] Comment ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [S] Side‑by‑side ",
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            ),
        ]);
        let help = Paragraph::new(vec![help_first, Self::semantic_legend()])
            .block(Block::default().borders(Borders::ALL))
            .alignment(Alignment::Center);
        f.render_widget(help, bottom);
    }
}
