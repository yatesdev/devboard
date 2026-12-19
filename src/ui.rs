use crate::app::{App, Comments};
use crate::model::Ticket;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Tabs, Wrap};
use ratatui::Frame;
use std::time::SystemTime;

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

fn status(app: &App) -> Line<'static> {
    let mut spans = vec![];
    if app.loading {
        spans.push(Span::from("loading… ").yellow());
    }
    if let Some(at) = app.loaded {
        spans.push(Span::from(format!("loaded {} ago ", age(at))).dim());
    }
    if let Some(e) = &app.error {
        spans.push(Span::from(format!("{e} ")).red());
    }
    if let Some(n) = &app.notice {
        spans.push(Span::from(format!("{n} ")).green());
    }
    let acts: Vec<String> = [('s', "start"), ('v', "review"), ('c', "coordinator"), ('o', "jira")]
        .iter()
        .filter(|(k, _)| app.action(*k).is_some())
        .map(|(k, n)| format!("{k} {n}"))
        .chain(app.selected().filter(|t| t.ticket_dir.is_some()).map(|_| if app.open { "e edit · h hunk" } else { "e edit" }.to_string()))
        .collect();
    let nav = if app.open { "tab switch · j/k scroll" } else { "h/l column · j/k card · enter open" };
    let back = if app.open { "q back" } else { "q quit" };
    let keys = [nav.to_string()].into_iter().chain(acts).chain(["r refresh".into(), back.into()]).collect::<Vec<_>>().join(" · ");
    spans.push(Span::from(keys).dim());
    Line::from(spans)
}

fn marker(text: String) -> Line<'static> {
    if text.contains('●') { Line::from(text).yellow() } else { Line::from(text).dim() }
}

fn card(t: &Ticket, width: usize) -> Vec<Line<'static>> {
    let head = format!("{} {}", t.key, t.summary);
    let prs: Vec<String> = t
        .prs
        .iter()
        .map(|p| {
            let n = p.changes + p.comments;
            let fb = if n > 0 { format!(" ✎{n}") } else { String::new() };
            format!("{}#{} {}{fb}", p.repo, p.number, p.state)
        })
        .collect();
    let clip = |s: String| s.chars().take(width).collect::<String>();
    let mut lines = vec![Line::from(clip(head))];
    if !prs.is_empty() {
        lines.push(Line::from(clip(format!("  {}", prs.join(", ")))).dim());
    }
    if let Some(m) = &t.marker {
        lines.push(marker(clip(format!("  {m}"))));
    }
    lines
}

fn board(f: &mut Frame, app: &App, area: Rect) {
    let Some(b) = &app.board else {
        f.render_widget(Paragraph::new(if app.loading { "Loading…" } else { "No board. Press r." }), area);
        return;
    };
    let cols = Layout::horizontal(vec![Constraint::Ratio(1, b.stages.len().max(1) as u32); b.stages.len()]).split(area);
    for (i, stage) in b.stages.iter().enumerate() {
        let tickets = app.column(i);
        let block = Block::bordered().title(format!(" {stage} ({}) ", tickets.len()));
        let width = cols[i].width.saturating_sub(2) as usize;
        let mut lines = vec![];
        for (r, t) in tickets.iter().enumerate() {
            let mut c = card(t, width);
            if i == app.col && r == app.row {
                c = c.into_iter().map(|l| l.patch_style(Style::new().add_modifier(Modifier::REVERSED))).collect();
            }
            lines.extend(c);
            lines.push(Line::from(""));
        }
        f.render_widget(Paragraph::new(lines).block(block), cols[i]);
    }
}

fn ticket(f: &mut Frame, app: &App, t: &Ticket, area: Rect) {
    let mut block = Block::bordered().title(format!(" {}  {} ─ {} ", t.key, t.summary, t.stage));
    if let Some(m) = &t.marker {
        block = block.title_top(marker(format!(" {m} ")).right_aligned());
    }
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(inner);
    let comments = app.comments.get(&t.key);
    let label = match comments {
        Some(Comments::Ready(c)) => format!("Comments {}", c.len()),
        _ => "Comments".into(),
    };
    f.render_widget(Tabs::new(vec!["Ticket".to_string(), label, "Plan".to_string()]).select(app.tab).highlight_style(Style::new().bold().reversed()), tabs);
    let lines = if app.tab == 0 {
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
    };
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((app.scroll, 0)), body);
}

pub fn draw(f: &mut Frame, app: &App) {
    let [main, foot] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    match app.selected() {
        Some(t) if app.open => ticket(f, app, t, main),
        _ => board(f, app, main),
    }
    f.render_widget(Paragraph::new(status(app)), foot);
}
