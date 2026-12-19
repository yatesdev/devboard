use crate::app::App;
use crate::model::{Board, Ticket};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph};
use ratatui::Frame;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// Parses an ISO 8601 time with a `Z`, `+HH:MM`, or `+HHMM` zone, as Jira and GitHub give it.
pub fn iso_age(s: &str) -> Option<SystemTime> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let zone = s[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let off = match zone.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let z = zone[1..].replace(':', "");
            let v = z.get(0..2)?.parse::<i64>().ok()? * 3600 + z.get(2..4)?.parse::<i64>().ok()? * 60;
            if sign == '+' { v } else { -v }
        }
        _ => 0,
    };
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let secs = days * 86400 + hh * 3600 + mm * 60 + ss - off;
    Some(UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).ok()?))
}

/// Renders Markdown with `tui-markdown` and returns owned lines. An autolink shows only its URL, not `url (url)`.
pub fn md(text: &str) -> Vec<Line<'static>> {
    use tui_markdown::pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
    let opts = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_GFM;
    let mut auto = vec![];
    let events = Parser::new_ext(text, opts).filter(|e| match e {
        Event::Start(Tag::Link { link_type, .. }) => {
            auto.push(matches!(link_type, LinkType::Autolink | LinkType::Email));
            !auto.last().copied().unwrap_or(false)
        }
        Event::End(TagEnd::Link) => !auto.pop().unwrap_or(false),
        _ => true,
    });
    let t = tui_markdown::Options::default().render_events(events);
    t.lines
        .into_iter()
        .map(|l| {
            let spans: Vec<Span<'static>> = l.spans.into_iter().map(|s| Span::styled(s.content.into_owned(), s.style)).collect();
            let line = Line::from(spans).style(t.style.patch(l.style));
            match l.alignment {
                Some(a) => line.alignment(a),
                None => line,
            }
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

pub fn marker_badge(t: &Ticket) -> Vec<Span<'static>> {
    marker(t).map(|(i, c, text)| badge(format!("{i} {text}"), c)).into_iter().collect()
}

/// The icon and color of a CI or check state.
pub fn check_style(state: &str) -> (char, Color) {
    match state {
        "SUCCESS" => ('\u{f00c}', Color::Green),
        "NEUTRAL" | "SKIPPED" => ('\u{f068}', DIM),
        "FAILURE" | "ERROR" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => ('\u{f00d}', Color::Red),
        _ => ('\u{f017}', Color::Yellow),
    }
}

pub fn review_span(review: &str) -> Option<Span<'static>> {
    match review {
        "APPROVED" => Some(Span::from("\u{f164} approved").fg(Color::Green)),
        "CHANGES_REQUESTED" => Some(Span::from("\u{f071} changes").fg(Color::Red)),
        "REVIEW_REQUIRED" => Some(Span::from("\u{f06e} review needed").fg(DIM)),
        _ => None,
    }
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
        if !p.info.ci.is_empty() && p.state == "open" {
            let (i, c) = check_style(&p.info.ci);
            out.push(Span::from(format!(" {i}")).fg(c));
        }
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
    let mut keys: Vec<(&str, &str)> = if app.open {
        let mut k = vec![("1-6", "section"), ("j/k", "item"), ("J/K", "scroll")];
        if app.section == crate::detail::ACTIVITY {
            k.push(("[ ]", "tab"));
        }
        match app.section {
            2 => k.push(("enter", "session")),
            3 => k.push(("enter", "open PR")),
            5 => k.push(("enter", "go")),
            _ => {}
        }
        k.push(("b", "board"));
        k
    } else {
        vec![("h/l", "column"), ("j/k", "card"), ("enter", "open")]
    };
    for (k, n) in [("s", "start"), ("v", "review"), ("c", "coordinator"), ("o", "jira")] {
        if k == "c" || app.action(k.chars().next().unwrap_or(' ')).is_some() {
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

pub fn draw(f: &mut Frame, app: &App) {
    let [main, foot] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    match (&app.board, app.selected()) {
        (_, Some(t)) if app.open => crate::detail::draw(f, app, t, main),
        (Some(b), _) => board(f, app, b, main),
        (None, _) => f.render_widget(Paragraph::new(if app.loading { "Loading…" } else { "No board. Press r." }), main),
    }
    keybar(f, app, foot);
}
