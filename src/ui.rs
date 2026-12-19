use crate::app::{App, Comments};
use crate::model::{Board, Ticket};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph, Tabs, Wrap};
use ratatui::Frame;
use std::time::SystemTime;

pub const FOCUS: Color = Color::Green;
pub const DIM: Color = Color::DarkGray;
const CARD: u16 = 5;

pub fn age(at: SystemTime) -> String {
    let s = SystemTime::now().duration_since(at).map_or(0, |d| d.as_secs());
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

/// Returns styled lines: headings bold, fenced code dim, `**x**` bold.
pub fn md(text: &str) -> Vec<Line<'static>> {
    let mut code = false;
    text.lines()
        .map(|l| {
            if l.starts_with("```") {
                code = !code;
                return Line::from(l.to_string()).dim();
            }
            if code {
                return Line::from(l.to_string()).dim();
            }
            if l.starts_with('#') {
                return Line::from(l.trim_start_matches('#').trim().to_string()).bold();
            }
            Line::from(
                l.split("**")
                    .enumerate()
                    .map(|(i, part)| if i % 2 == 1 { Span::from(part.to_string()).bold() } else { Span::from(part.to_string()) })
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

pub fn stage_style(stage: &str) -> (char, Color) {
    match stage {
        "In Progress" => ('\u{f04b}', Color::Green),
        "Review: mine" => ('\u{f407}', Color::Blue),
        _ => ('\u{f06e}', Color::Magenta),
    }
}

/// The marker as an icon, a color, and its text without the `●`.
fn marker(t: &Ticket) -> Option<(char, Color, String)> {
    let text = t.marker.as_deref()?.trim_start_matches("● ").to_string();
    let (icon, color) = match text.split(' ').next().unwrap_or("") {
        "waiting" => ('\u{f017}', Color::Yellow),
        "question" => ('\u{f128}', Color::Yellow),
        "review" => ('\u{f00c}', Color::Yellow),
        "working" => ('\u{f110}', Color::Cyan),
        "planning" => ('\u{f0ae}', DIM),
        _ => ('\u{f419}', Color::Magenta),
    };
    Some((icon, color, text))
}

pub fn badge(text: String, color: Color) -> Span<'static> {
    Span::from(format!(" {text} ")).fg(Color::Black).bg(color).bold()
}

fn marker_badge(t: &Ticket) -> Vec<Span<'static>> {
    marker(t).map(|(i, c, text)| badge(format!("{i} {text}"), c)).into_iter().collect()
}

fn pr_spans(t: &Ticket) -> Vec<Span<'static>> {
    let mut out = vec![];
    for p in &t.prs {
        let (icon, color) = match p.state.as_str() {
            "merged" => ('\u{f419}', Color::Magenta),
            "open" => ('\u{f407}', Color::Green),
            _ => ('\u{f407}', Color::Red),
        };
        out.push(Span::from(format!("{icon} ")).fg(color));
        out.push(Span::from(format!("{}#{}", p.repo, p.number)).fg(Color::Gray));
        let n = p.changes + p.comments;
        if n > 0 {
            out.push(Span::from(format!(" \u{f075} {n}")).fg(Color::Yellow));
        }
        out.push(Span::from("  "));
    }
    out
}

pub fn rounded(title: Line<'static>, focused: bool) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if focused { Style::new().fg(FOCUS).bold() } else { Style::new().fg(DIM) })
        .title(title)
}

fn keybar(f: &mut Frame, app: &App, area: Rect) {
    let mut keys: Vec<(&str, &str)> =
        if app.open { vec![("tab", "tab"), ("j/k", "scroll"), ("b", "board")] } else { vec![("h/l", "column"), ("j/k", "card"), ("enter", "open")] };
    for (k, n) in [("s", "start"), ("v", "review"), ("c", "coordinator"), ("o", "jira")] {
        if app.action(k.chars().next().unwrap_or(' ')).is_some() {
            keys.push((k, n));
        }
    }
    if app.selected().is_some_and(|t| t.ticket_dir.is_some()) {
        keys.push(("e", "edit"));
        if app.open {
            keys.push(("h", "hunk"));
        }
    }
    keys.extend([("r", "refresh"), ("q", if app.open { "back" } else { "quit" })]);
    let mut spans = vec![];
    for (i, (k, n)) in keys.iter().enumerate() {
        if i > 0 {
            spans.push(Span::from(" │ ").fg(DIM));
        }
        spans.push(Span::from(*k).fg(Color::Blue).bold());
        spans.push(Span::from(format!(" {n}")).fg(Color::Gray));
    }
    let mut right = vec![];
    if let Some(e) = &app.error {
        right.push(Span::from(format!("\u{f071} {e} ")).fg(Color::Red));
    } else if let Some(n) = &app.notice {
        right.push(Span::from(format!("\u{f00c} {n} ")).fg(Color::Green));
    }
    if app.loading {
        right.push(Span::from("\u{f110} loading ").fg(Color::Yellow));
    } else if let Some(at) = app.loaded {
        right.push(Span::from(format!("\u{f017} {}", age(at))).fg(DIM));
    }
    let right = Line::from(right);
    let [l, r] = Layout::horizontal([Constraint::Min(0), Constraint::Length(right.width() as u16 + 1)]).areas(area);
    f.render_widget(Paragraph::new(Line::from(spans)), l);
    f.render_widget(Paragraph::new(right.right_aligned()), r);
}

/// Kanban columns of cards. The selected card has a thick green border.
fn board(f: &mut Frame, app: &App, b: &Board, area: Rect) {
    let cols = Layout::horizontal(vec![Constraint::Ratio(1, b.stages.len().max(1) as u32); b.stages.len()]).spacing(1).split(area);
    for (i, stage) in b.stages.iter().enumerate() {
        let tickets = app.column(i);
        let (icon, color) = stage_style(stage);
        let title = Line::from(vec![Span::from(format!(" {icon} {stage} ")).fg(color).bold(), badge(tickets.len().to_string(), color)]);
        let col = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(if i == app.col { color } else { DIM })).title(title);
        let inner = col.inner(cols[i]);
        f.render_widget(col, cols[i]);
        let fit = (inner.height / CARD).max(1) as usize;
        let skip = if i == app.col { (app.row + 1).saturating_sub(fit) } else { 0 };
        for (n, (r, t)) in tickets.iter().enumerate().skip(skip).take(fit).enumerate() {
            let rect = Rect { y: inner.y + n as u16 * CARD, height: CARD.min(inner.height), ..inner };
            let sel = i == app.col && r == app.row;
            let card = Block::bordered()
                .border_type(if sel { BorderType::Thick } else { BorderType::Rounded })
                .border_style(Style::new().fg(if sel { FOCUS } else { DIM }))
                .padding(Padding::horizontal(1));
            let lines = vec![
                Line::from([vec![Span::from(format!("{} ", t.key)).fg(color).bold()], marker_badge(t)].concat()),
                Line::from(t.summary.clone()).fg(if sel { Color::White } else { Color::Gray }),
                Line::from(pr_spans(t)),
            ];
            f.render_widget(Paragraph::new(lines).block(card), rect);
        }
    }
}

fn tab_titles(app: &App, t: &Ticket) -> Vec<String> {
    let label = match app.comments.get(&t.key) {
        Some(Comments::Ready(c)) => format!("Comments {}", c.len()),
        _ => "Comments".into(),
    };
    vec!["Ticket".to_string(), label, "Plan".to_string()]
}

fn body_lines(app: &App, t: &Ticket) -> Vec<Line<'static>> {
    let comments = app.comments.get(&t.key);
    if app.tab == 0 {
        md(if t.description.is_empty() { "No description." } else { &t.description })
    } else if app.tab == 2 {
        match t.ticket_dir.as_ref().and_then(|d| std::fs::read_to_string(std::path::Path::new(d).join("PLAN.md")).ok()) {
            Some(plan) => md(&plan),
            None => vec![Line::from("No ticket folder. The coordinator has not started.")],
        }
    } else {
        match comments {
            None | Some(Comments::Loading) => vec![Line::from("Loading comments…")],
            Some(Comments::Failed(e)) => vec![Line::from(e.clone()).red()],
            Some(Comments::Ready(c)) if c.is_empty() => vec![Line::from("No comments.")],
            Some(Comments::Ready(c)) => c
                .iter()
                .flat_map(|c| {
                    let when = c.created.chars().take(16).collect::<String>().replace('T', " ");
                    std::iter::once(Line::from(format!("{} · {when}", c.author)).bold().cyan())
                        .chain(md(&c.body))
                        .chain(std::iter::once(Line::from("")))
                })
                .collect(),
        }
    }
}

fn ticket(f: &mut Frame, app: &App, t: &Ticket, area: Rect) {
    let (icon, color) = stage_style(&t.stage);
    let title = Line::from(vec![Span::from(format!(" {} ", t.key)).fg(color).bold(), Span::from(format!("{} ", t.summary))]);
    let block = rounded(title, true).padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let mut head = vec![Line::from(
        [vec![Span::from(format!("{icon} {}", t.stage)).fg(color), Span::from(format!("  \u{f007} {}  ", t.assignee)).fg(Color::Gray)], marker_badge(t)].concat(),
    )];
    if !t.prs.is_empty() {
        head.push(Line::from(pr_spans(t)));
    }
    let [h, tabs, body] = Layout::vertical([Constraint::Length(head.len() as u16 + 1), Constraint::Length(2), Constraint::Min(0)]).areas(inner);
    f.render_widget(Paragraph::new(head), h);
    f.render_widget(
        Tabs::new(tab_titles(app, t))
            .select(app.tab)
            .style(Style::new().fg(Color::Gray))
            .highlight_style(Style::new().fg(FOCUS).bold().underlined())
            .divider(Span::from("│").fg(DIM)),
        tabs,
    );
    f.render_widget(Paragraph::new(body_lines(app, t)).wrap(Wrap { trim: false }).scroll((app.scroll, 0)), body);
}

pub fn draw(f: &mut Frame, app: &App) {
    let [main, foot] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    match (&app.board, app.selected()) {
        (_, Some(t)) if app.open => ticket(f, app, t, main),
        (Some(b), _) => board(f, app, b, main),
        (None, _) => f.render_widget(Paragraph::new(if app.loading { "Loading…" } else { "No board. Press r." }), main),
    }
    keybar(f, app, foot);
}
