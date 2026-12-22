use crate::app::App;
use crate::model::Ticket;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph};
use ratatui::Frame;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FOCUS: Color = Color::Green;
pub const DIM: Color = Color::DarkGray;
const CARD: u16 = 5;

/// The time from AT to NOW, as `5s`, `3m`, `2h`, or `4d`. With no NOW, `0s`.
pub fn age(at: SystemTime, now: Option<SystemTime>) -> String {
    let s = now.and_then(|n| n.duration_since(at).ok()).map_or(0, |d| d.as_secs());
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
        "Review: others" => ('\u{f0c0}', Color::Cyan),
        "Ready for Release" => ('\u{f135}', Color::Yellow),
        _ => ('\u{f06e}', Color::Magenta),
    }
}

/// The marker as a color and its text without the `●`.
fn marker(t: &Ticket) -> Option<(Color, String)> {
    let text = t.marker.as_deref()?.trim_start_matches("● ").to_string();
    let color = match text.split(' ').next().unwrap_or("") {
        "waiting" | "question" | "review" => Color::Yellow,
        "working" => Color::Cyan,
        "planning" => DIM,
        _ => Color::Magenta,
    };
    Some((color, text))
}

pub fn badge(text: String, color: Color) -> Span<'static> {
    Span::from(format!(" {text} ")).fg(Color::Black).bg(color).bold()
}

pub fn marker_badge(t: &Ticket) -> Vec<Span<'static>> {
    marker(t).map(|(c, text)| badge(text, c)).into_iter().collect()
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
    let keys: Vec<(&str, &str)> = crate::keys::bindings(app).into_iter().filter_map(|b| b.bar).collect();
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
    } else if let Some(b) = app.board.as_ref().filter(|b| !b.warnings.is_empty()) {
        right.push(Span::from(format!("\u{f071} {} ", b.warnings.join(" · "))).fg(Color::Yellow));
    }
    if let Some(p) = &app.project {
        right.push(Span::from(format!("\u{f0b0} {p} ")).fg(Color::Blue));
    }
    if app.loading {
        right.push(Span::from("\u{f110} loading ").fg(Color::Yellow));
    } else if let Some(at) = app.loaded {
        right.push(Span::from(format!("\u{f017} {}", age(at, app.now))).fg(DIM));
    }
    let right = Line::from(right);
    let [l, r] = Layout::horizontal([Constraint::Min(0), Constraint::Length(right.width() as u16 + 1)]).areas(area);
    f.render_widget(Paragraph::new(Line::from(spans)), l);
    f.render_widget(Paragraph::new(right.right_aligned()), r);
}

/// Kanban columns of cards. The selected card has a thick green border.
fn board(f: &mut Frame, app: &App, area: Rect) {
    let stages = app.stages();
    let slots = app.slots();
    let cols = Layout::horizontal(vec![Constraint::Ratio(1, slots.len().max(1) as u32); slots.len()]).spacing(1).split(area);
    let mut rects = vec![];
    for (slot, col) in slots.iter().zip(cols.iter()) {
        let share = col.height / slot.len() as u16;
        let fit = |i: usize| Constraint::Length((2 + CARD * app.cards(i).len() as u16).min(share));
        let heights: Vec<Constraint> = slot.iter().enumerate().map(|(n, &i)| if n + 1 == slot.len() { Constraint::Fill(1) } else { fit(i) }).collect();
        rects.extend(Layout::vertical(heights).split(*col).iter().copied());
    }
    for (i, stage) in stages.into_iter().enumerate() {
        let area = rects[i];
        let tickets = app.cards(i);
        let mut keys: Vec<&str> = tickets.iter().map(|(_, t)| t.key.as_str()).collect();
        keys.sort();
        keys.dedup();
        let (_, color) = stage_style(stage);
        let title = Line::from(vec![Span::from(format!(" {stage} ")).fg(color).bold(), badge(keys.len().to_string(), color)]);
        let col = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(if i == app.col { color } else { DIM })).title(title);
        let inner = col.inner(area);
        f.render_widget(col, area);
        let fit = (inner.height / CARD).max(1) as usize;
        let skip = if i == app.col { (app.row + 1).saturating_sub(fit) } else { 0 };
        for (n, (r, (repo, t))) in tickets.iter().enumerate().skip(skip).take(fit).enumerate() {
            let rect = Rect { y: inner.y + n as u16 * CARD, height: CARD.min(inner.height), ..inner };
            let sel = i == app.col && r == app.row;
            let card = Block::bordered()
                .border_type(if sel { BorderType::Thick } else { BorderType::Rounded })
                .border_style(Style::new().fg(if sel { FOCUS } else { DIM }))
                .padding(Padding::horizontal(1))
                .title(if repo.is_empty() { Line::default() } else { Line::from(format!(" {repo} ")).fg(Color::Gray) });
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
        (Some(_), _) => board(f, app, main),
        (None, _) => f.render_widget(Paragraph::new(if app.loading { "Loading…" } else { "No board. Press r." }), main),
    }
    keybar(f, app, foot);
    if let Some(h) = &app.help {
        help(f, app, h, f.area());
    }
}

/// The `?` window: the keys of the current view, then the global keys, as lazygit shows them.
fn help(f: &mut Frame, app: &App, h: &crate::app::Help, area: Rect) {
    let rows = crate::keys::filtered(app, &h.filter);
    let width = (area.width * 6 / 10).clamp(40.min(area.width), 90);
    let height = (rows.len() as u16 + 6).min(area.height * 8 / 10).max(8.min(area.height));
    let rect = Rect { x: area.x + (area.width - width) / 2, y: area.y + (area.height - height) / 2, width, height };
    let mut lines = vec![];
    let mut sel = None;
    for (i, b) in rows.iter().enumerate() {
        if i == 0 || rows[i - 1].global != b.global {
            if i > 0 {
                lines.push(Line::from(""));
            }
            let title = if b.global { "Global" } else if app.open { "Ticket view" } else { "Board" };
            lines.push(Line::from(title).fg(FOCUS).bold());
        }
        if i == h.sel {
            sel = Some(lines.len());
        }
        let line = Line::from(vec![Span::from(format!(" {:<10}", b.key)).fg(Color::Blue).bold(), Span::from(b.desc.clone())]);
        lines.push(if i == h.sel { line.style(Style::new().bg(Color::Blue).fg(Color::Black)) } else { line });
    }
    if rows.is_empty() {
        lines.push(Line::from(" No keys match.").fg(DIM));
    }
    let filter = if h.typing || !h.filter.is_empty() {
        Line::from(vec![Span::from(" / ").fg(Color::Blue).bold(), Span::from(h.filter.clone()), Span::from(if h.typing { "█" } else { "" })])
    } else {
        Line::from(" / filter │ enter run │ esc close ").fg(DIM)
    };
    let block = rounded(Line::from(" Keybindings ").fg(FOCUS).bold(), true).title_bottom(filter);
    let inner = block.inner(rect).height as usize;
    let top = sel.map_or(0, |s| s.saturating_sub(inner.saturating_sub(1)));
    f.render_widget(ratatui::widgets::Clear, rect);
    f.render_widget(Paragraph::new(lines).scroll((top as u16, 0)).block(block), rect);
}
