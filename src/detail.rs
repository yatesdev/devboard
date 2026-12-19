//! The detail view: sidebar sections at the left, the selected item of the focused section at the right.
use crate::app::{App, Fetch};
use crate::local::{canon, parse_inbox, parse_plan, parse_slices, slice_state, InboxLine, RepoLine, Slice};
use crate::model::{Extra, Link, Ticket};
use crate::ui::{badge, check_style, iso_age, md, review_span, rounded, stage_style, DIM, FOCUS};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListState, Padding, Paragraph, Wrap};
use ratatui::Frame;

pub const SECTIONS: [(char, &str); 6] =
    [('\u{f145}', "Ticket"), ('\u{f0ae}', "Plan"), ('\u{f126}', "Repos"), ('\u{f407}', "PRs"), ('\u{f0f3}', "Activity"), ('\u{f0c1}', "Links")];
pub const ACTIVITY: usize = 4;
const TABS: [&str; 2] = ["Activity", "Comments"];

fn extra<'a>(app: &'a App, t: &Ticket) -> Option<&'a Extra> {
    match app.extra.get(&t.key) {
        Some(Fetch::Ready(x)) => Some(x),
        _ => None,
    }
}

pub fn links<'a>(app: &'a App, t: &Ticket) -> &'a [Link] {
    extra(app, t).map_or(&[], |x| &x.links)
}

fn link_style(kind: &str) -> (char, Color) {
    match kind {
        "parent" => ('\u{f0e8}', Color::Magenta),
        "is blocked by" => ('\u{f023}', Color::Red),
        "blocks" => ('\u{f05e}', Color::Yellow),
        "sub-task" => ('\u{f0ae}', Color::Blue),
        _ => ('\u{f0c1}', Color::Gray),
    }
}

fn is_closed(status: &str) -> bool {
    matches!(status, "Done" | "Closed" | "Resolved")
}

fn on_board(app: &App, key: &str) -> bool {
    app.board.as_ref().is_some_and(|b| b.tickets.iter().any(|t| t.key == key))
}

fn when(iso: &str) -> String {
    iso_age(iso).map(crate::ui::age).unwrap_or_else(|| iso.chars().take(10).collect())
}

fn type_icon(t: &str) -> (char, Color) {
    match t {
        "Bug" => ('\u{f188}', Color::Red),
        "Story" => ('\u{f02e}', Color::Green),
        "Task" | "Sub-task" | "Subtask" => ('\u{f14a}', Color::Blue),
        _ => ('\u{f005}', Color::Cyan),
    }
}

fn priority_icon(p: &str) -> (char, Color) {
    match p {
        "Highest" | "Blocker" | "Critical" => ('\u{f062}', Color::Red),
        "High" => ('\u{f062}', Color::Yellow),
        "Low" | "Lowest" => ('\u{f063}', Color::Blue),
        _ => ('\u{f068}', Color::Gray),
    }
}

/// The fixed lines of the Ticket section.
fn facts(app: &App, t: &Ticket) -> Vec<Line<'static>> {
    let (icon, color) = stage_style(&t.stage);
    let dim = |s: String| Span::from(s).fg(DIM);
    let mut first = vec![Span::from(format!("{icon} {}", t.stage)).fg(color).bold()];
    if let Some(m) = &t.marker {
        first.push(Span::from("  "));
        first.push(badge(m.trim_start_matches("● ").to_string(), if m.contains('●') { Color::Yellow } else { Color::Cyan }));
    }
    let mut lines = vec![Line::from(first)];
    let mut kind = vec![];
    if !t.issue_type.is_empty() {
        let (i, c) = type_icon(&t.issue_type);
        kind.extend([Span::from(format!("{i} {}", t.issue_type)).fg(c), Span::from("   ")]);
    }
    if !t.priority.is_empty() {
        let (i, c) = priority_icon(&t.priority);
        kind.push(Span::from(format!("{i} {}", t.priority)).fg(c));
    }
    if !kind.is_empty() {
        lines.push(Line::from(kind));
    }
    let mut who = vec![Span::from(format!("\u{f007} {}", t.assignee)).fg(Color::Gray)];
    match app.extra.get(&t.key) {
        Some(Fetch::Ready(x)) if !x.updated.is_empty() => who.push(dim(format!("   \u{f017} {} ago", when(&x.updated)))),
        Some(Fetch::Loading) => who.push(dim("   \u{f110}".into())),
        _ => {}
    }
    lines.push(Line::from(who));
    let blockers = links(app, t).iter().filter(|l| l.kind == "is blocked by" && !is_closed(&l.status)).count();
    if blockers > 0 {
        lines.push(Line::from(badge(format!("\u{f023} blocked by {blockers}"), Color::Red)));
    }
    if let Some(p) = links(app, t).iter().find(|l| l.kind == "parent") {
        lines.push(Line::from(vec![
            Span::from(format!("\u{f0e8} {} ", p.key)).fg(Color::Magenta),
            Span::from(p.summary.clone()).fg(Color::Gray),
            dim(format!(" [{}]", p.status)),
        ]));
    }
    lines
}

/// The selectable rows of section S.
pub fn rows(app: &App, t: &Ticket, s: usize) -> Vec<Line<'static>> {
    match s {
        1 => plan(t).map_or_else(Vec::new, |p| {
            p.slices
                .iter()
                .enumerate()
                .map(|(n, s)| {
                    let state = slice_state(s, &p.repos);
                    let (icon, color) = state_style(&state);
                    Line::from(vec![Span::from(format!("{icon} {:<8}", state)).fg(color), Span::from(format!("{} ", n + 1)).fg(DIM), Span::from(s.text.clone())])
                })
                .collect()
        }),
        2 => repos(t)
            .iter()
            .map(|r| {
                let (icon, color) = state_style(&r.state);
                let mut spans = vec![Span::from(format!("{icon} ")).fg(color), Span::from(format!("{:<16}", base(&r.repo))), agent_span(agent(app, &r.wt))];
                if let Some(g) = app.git.get(&r.wt) {
                    spans.push(Span::from(format!("  \u{f062}{}", g.ahead)).fg(Color::Cyan));
                    if g.dirty > 0 {
                        spans.push(Span::from(format!(" \u{f067}{}", g.dirty)).fg(Color::Yellow));
                    }
                }
                Line::from(spans)
            })
            .collect(),
        3 => t
            .prs
            .iter()
            .map(|p| {
                let i = &p.info;
                let (icon, color) = pr_state(p);
                let mut spans = vec![Span::from(format!("{icon} ")).fg(color), Span::from(format!("#{} ", p.number)).fg(Color::Cyan), Span::from(format!("{:<14}", p.repo))];
                if !i.ci.is_empty() {
                    let (c, cc) = check_style(&i.ci);
                    spans.push(Span::from(format!("{c} ")).fg(cc));
                }
                if let Some(r) = review_span(&i.review) {
                    spans.push(Span::from(r.content.chars().next().unwrap_or(' ').to_string()).style(r.style));
                }
                spans.push(Span::from(format!(" +{}", i.additions)).fg(Color::Green));
                spans.push(Span::from(format!(" −{}", i.deletions)).fg(Color::Red));
                if !i.threads.is_empty() {
                    spans.push(Span::from(format!("  \u{f075} {}", i.threads.len())).fg(Color::Yellow));
                }
                Line::from(spans)
            })
            .collect(),
        ACTIVITY if app.sub == 0 => inbox(t)
            .into_iter()
            .map(|(l, new)| {
                let (icon, color) = kind_style(&l.kind);
                let text = Span::from(l.text);
                Line::from(vec![
                    Span::from(if new { "\u{f111} " } else { "  " }).fg(Color::Yellow),
                    Span::from(format!("{icon} ")).fg(color),
                    Span::from(format!("{:>3} ", when(&l.time))).fg(DIM),
                    Span::from(format!("{} ", base(&l.repo))).fg(Color::Gray),
                    if new { text.bold() } else { text },
                ])
            })
            .collect(),
        ACTIVITY if app.sub == 1 => match extra(app, t) {
            Some(x) => x
                .comments
                .iter()
                .map(|c| Line::from(vec![Span::from(c.author.clone()).fg(Color::Cyan), Span::from(format!("  {}", when(&c.created))).fg(DIM)]))
                .collect(),
            _ => vec![],
        },
        5 => links(app, t)
            .iter()
            .map(|l| {
                let (icon, color) = link_style(&l.kind);
                let key = Span::from(format!("{} ", l.key)).fg(Color::Magenta);
                Line::from(vec![
                    Span::from(format!("{icon} ")).fg(color),
                    Span::from(format!("{:<13} ", l.kind)).fg(DIM),
                    if on_board(app, &l.key) { key.bold().underlined() } else { key },
                    Span::from(l.summary.clone()).fg(if is_closed(&l.status) { DIM } else { Color::Reset }),
                ])
            })
            .collect(),
        _ => vec![],
    }
}

struct Plan {
    read: usize,
    text: String,
    repos: Vec<RepoLine>,
    slices: Vec<Slice>,
}

fn plan(t: &Ticket) -> Option<Plan> {
    let text = std::fs::read_to_string(std::path::Path::new(t.ticket_dir.as_ref()?).join("PLAN.md")).ok()?;
    let (repos, read) = parse_plan(&text);
    let slices = parse_slices(&text);
    Some(Plan { read, text, repos, slices })
}

/// The inbox lines of T, newest first, each with true when the coordinator has not read it.
fn inbox(t: &Ticket) -> Vec<(InboxLine, bool)> {
    let Some(dir) = &t.ticket_dir else { return vec![] };
    let read = plan(t).map_or(0, |p| p.read);
    let text = std::fs::read_to_string(std::path::Path::new(dir).join("inbox.md")).unwrap_or_default();
    let mut lines: Vec<(InboxLine, bool)> = parse_inbox(&text).into_iter().enumerate().map(|(i, l)| (l, i >= read)).collect();
    lines.reverse();
    lines
}

fn kind_style(kind: &str) -> (char, Color) {
    match kind {
        "ready" => ('\u{f00c}', Color::Green),
        "question" => ('\u{f128}', Color::Yellow),
        "contract" => ('\u{f15c}', Color::Blue),
        _ => ('\u{f27a}', Color::Cyan),
    }
}

/// The repo sessions of T: the plan repo lines, else the worktree of the user's brief.
pub fn repos(t: &Ticket) -> Vec<RepoLine> {
    match plan(t) {
        Some(p) if !p.repos.is_empty() => p.repos,
        _ => t.worktree.iter().map(|w| RepoLine { repo: t.root.clone().unwrap_or_default(), wt: w.clone(), ..Default::default() }).collect(),
    }
}

fn base(path: &str) -> String {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path).to_string()
}

/// The herdr status of the Claude pane in WT, if one runs there.
pub fn agent<'a>(app: &'a App, wt: &str) -> Option<&'a str> {
    let dir = canon(wt);
    app.panes.iter().find(|(d, _)| *d == dir).map(|(_, s)| s.as_str())
}

fn agent_span(status: Option<&str>) -> Span<'static> {
    match status {
        Some("working") => Span::from("\u{f110} working").fg(Color::Cyan),
        Some(s) => Span::from(format!("\u{f017} {s}")).fg(Color::Yellow),
        None => Span::from("\u{f05e} no session").fg(DIM),
    }
}

const STEPS: [&str; 5] = ["planned", "working", "review", "pr", "merged"];

/// The plan states as a line of steps, with the current one marked.
fn stepper(state: &str) -> Line<'static> {
    let at = STEPS.iter().position(|s| *s == if state == "question" { "working" } else { state });
    let mut spans = vec![];
    for (i, step) in STEPS.iter().enumerate() {
        if i > 0 {
            spans.push(Span::from(" ─ ").fg(DIM));
        }
        spans.push(match at {
            Some(a) if i < a => Span::from(format!("\u{f00c} {step}")).fg(Color::Green),
            Some(a) if i == a => Span::from(format!("\u{f192} {}", if state == "question" { "question" } else { step })).fg(Color::Yellow).bold(),
            _ => Span::from(format!("\u{f10c} {step}")).fg(DIM),
        });
    }
    Line::from(spans)
}

fn pr_state(p: &crate::model::Pr) -> (char, Color) {
    match p.state.as_str() {
        "merged" => ('\u{f419}', Color::Magenta),
        "open" if p.info.draft => ('\u{f407}', DIM),
        "open" => ('\u{f407}', Color::Green),
        _ => ('\u{f407}', Color::Red),
    }
}

fn pr_panel(p: &crate::model::Pr) -> Vec<Line<'static>> {
    let i = &p.info;
    let (icon, color) = pr_state(p);
    let mut head = vec![badge(format!("{icon} {}", p.state), color)];
    if let Some(r) = review_span(&i.review) {
        head.extend([Span::from("  "), r]);
    }
    if !i.ci.is_empty() {
        let (c, cc) = check_style(&i.ci);
        head.push(Span::from(format!("  {c} CI {}", i.ci.to_lowercase())).fg(cc));
    }
    let total = (i.additions + i.deletions).max(1);
    let plus = (i.additions * 20).div_ceil(total) as usize;
    let mut lines = vec![
        Line::from(head),
        Line::from(""),
        Line::from(vec![
            Span::from(format!("+{} ", i.additions)).fg(Color::Green),
            Span::from(format!("−{} ", i.deletions)).fg(Color::Red),
            Span::from(format!("in {} files  ", i.files)).fg(DIM),
            Span::from("▇".repeat(plus.min(20))).fg(Color::Green),
            Span::from("▇".repeat(20 - plus.min(20))).fg(Color::Red),
        ]),
    ];
    if !i.reviewers.is_empty() {
        lines.push(Line::from(vec![Span::from("requested  ").fg(DIM), Span::from(i.reviewers.join(", "))]));
    }
    lines.push(Line::from(p.url.clone()).fg(Color::Blue));
    if !i.checks.is_empty() {
        lines.extend([Line::from(""), Line::from(format!("\u{f0ae} Checks {}", i.checks.len())).bold()]);
        lines.extend(i.checks.iter().map(|c| {
            let (ci, cc) = check_style(&c.state);
            Line::from(vec![Span::from(format!("  {ci} ")).fg(cc), Span::from(c.name.clone())])
        }));
    }
    lines.extend([Line::from(""), Line::from(format!("\u{f075} Open threads {}", i.threads.len())).bold()]);
    for t in &i.threads {
        let at = t.line.map_or(String::new(), |l| format!(":{l}"));
        lines.push(Line::from(vec![Span::from(format!("  {}{at}", t.path)).fg(Color::Cyan), Span::from(format!("  {}", t.author)).fg(DIM)]));
        lines.extend(md(&t.body).into_iter().take(6).map(|l| Line::from([vec![Span::from("    ")], l.spans].concat())));
    }
    lines
}

fn is_done(state: &str) -> bool {
    matches!(state, "done" | "pr" | "merged")
}

/// The icon and color of a plan or repo state.
pub fn state_style(state: &str) -> (char, Color) {
    match state {
        s if is_done(s) => ('\u{f00c}', Color::Green),
        "working" => ('\u{f04b}', Color::Cyan),
        "review" => ('\u{f192}', Color::Yellow),
        "question" => ('\u{f128}', Color::Yellow),
        _ => ('\u{f10c}', DIM),
    }
}

fn progress(p: &Plan) -> Vec<Span<'static>> {
    let total = p.slices.len();
    let done = p.slices.iter().filter(|s| is_done(&slice_state(s, &p.repos))).count();
    let fill = (done * 10).checked_div(total).unwrap_or(0);
    vec![
        Span::from(" "),
        Span::from("█".repeat(fill)).fg(Color::Green),
        Span::from("░".repeat(10 - fill)).fg(DIM),
        Span::from(format!(" {done}/{total}")).fg(DIM),
    ]
}

/// The title and lines of the right panel for item ITEM of section S. For a slice, the panel starts at its line.
fn main(app: &App, t: &Ticket, s: usize, item: usize) -> (String, Vec<Line<'static>>) {
    let (name, lines) = panel(app, t, s, item);
    let Some(p) = plan(t).filter(|_| s == 1) else { return (name, lines) };
    let Some(from) = p.slices.get(item).map(|sel| sel.line) else { return (name, lines) };
    let to = from + 1 + p.text.lines().skip(from + 1).take_while(|l| l.starts_with(' ')).count();
    let hl = Style::new().bg(Color::Indexed(236));
    let lines = lines.into_iter().enumerate().skip(from).map(|(i, l)| if i < to { l.patch_style(hl) } else { l }).collect();
    (format!("{name} · slice {}", item + 1), lines)
}

fn panel(app: &App, t: &Ticket, s: usize, item: usize) -> (String, Vec<Line<'static>>) {
    let none = |s: &str| vec![Line::from(s.to_string()).fg(DIM)];
    match s {
        0 => ("Description".into(), if t.description.is_empty() { none("No description.") } else { md(&t.description) }),
        1 => ("PLAN.md".into(), plan(t).map_or_else(|| none("No ticket folder. Press s to start the coordinator."), |p| md(&p.text))),
        2 => match repos(t).into_iter().nth(item) {
            Some(r) => {
                let mut lines = vec![stepper(&r.state), Line::from("")];
                lines.push(Line::from(vec![Span::from("session  ").fg(DIM), agent_span(agent(app, &r.wt))]));
                if !r.wt.is_empty() {
                    lines.push(Line::from(vec![Span::from("worktree ").fg(DIM), Span::from(r.wt.clone()).fg(Color::Gray)]));
                }
                if !r.last.is_empty() {
                    lines.push(Line::from(vec![Span::from("last     ").fg(DIM), Span::from(r.last.clone())]));
                }
                if let Some(g) = app.git.get(&r.wt) {
                    lines.extend([Line::from(""), Line::from(format!("\u{f417} Commits {}", g.ahead)).bold()]);
                    lines.extend(g.log.iter().map(|l| {
                        let (hash, rest) = l.split_once(' ').unwrap_or((l, ""));
                        Line::from(vec![Span::from(format!("{hash} ")).fg(Color::Cyan), Span::from(rest.to_string())])
                    }));
                    lines.extend([Line::from(""), Line::from(format!("\u{f440} Changes, {} not committed", g.dirty)).bold()]);
                    lines.extend(g.stat.iter().map(|l| Line::from(l.clone()).fg(Color::Gray)));
                }
                let branch = if r.branch.is_empty() { String::new() } else { format!(" · {}", r.branch) };
                (format!("{}{branch}", base(&r.repo)), lines)
            }
            None => ("Repos".into(), none("No repo sessions. Press s to start the coordinator.")),
        },
        3 => match t.prs.get(item) {
            Some(p) => (format!("{}#{}{}", p.repo, p.number, if p.info.draft { " · draft" } else { "" }), pr_panel(p)),
            None => ("PRs".into(), none("No pull requests.")),
        },
        ACTIVITY if app.sub == 0 => match inbox(t).into_iter().nth(item) {
            Some((l, new)) => {
                let (icon, color) = kind_style(&l.kind);
                let mut head = vec![badge(format!("{icon} {}", l.kind), color), Span::from(format!("  {} ", base(&l.repo))).fg(Color::Gray)];
                if new {
                    head.push(Span::from(" new").fg(Color::Yellow).bold());
                }
                (format!("{} ago · {}", when(&l.time), l.time), vec![Line::from(head), Line::from(""), Line::from(l.text)])
            }
            None => ("Activity".into(), none(if t.ticket_dir.is_some() { "No reports yet." } else { "No ticket folder. Press s to start the coordinator." })),
        },
        ACTIVITY if app.sub == 1 => match app.extra.get(&t.key) {
            None | Some(Fetch::Loading) => ("Comments".into(), none("Loading comments…")),
            Some(Fetch::Failed(e)) => ("Comments".into(), vec![Line::from(e.clone()).red()]),
            Some(Fetch::Ready(x)) => match x.comments.get(item) {
                Some(c) => (format!("{} · {}", c.author, c.created.chars().take(16).collect::<String>().replace('T', " ")), md(&c.body)),
                None => ("Comments".into(), none("No comments.")),
            },
        },
        5 => match links(app, t).get(item) {
            Some(l) => {
                let (icon, color) = link_style(&l.kind);
                let next = if on_board(app, &l.key) { "Enter selects it on the board." } else { "Enter opens it in Jira." };
                let lines = vec![
                    Line::from(vec![badge(format!("{icon} {}", l.kind), color), Span::from(format!("  {}", l.status)).fg(if is_closed(&l.status) { Color::Green } else { Color::Gray })]),
                    Line::from(""),
                    Line::from(l.summary.clone()).bold(),
                    Line::from(""),
                    Line::from(next).fg(DIM),
                ];
                (l.key.clone(), lines)
            }
            None => ("Links".into(), none("No links.")),
        },
        _ => (SECTIONS[s].1.into(), none("Nothing here yet.")),
    }
}

fn title(app: &App, t: &Ticket, s: usize, focused: bool, count: usize) -> Line<'static> {
    let (icon, name) = SECTIONS[s];
    let mut spans = vec![Span::from(format!(" [{}] {icon} ", s + 1)).fg(if focused { FOCUS } else { DIM })];
    if s == ACTIVITY {
        for (i, tab) in TABS.iter().enumerate() {
            if i > 0 {
                spans.push(Span::from(" │ ").fg(DIM));
            }
            let on = i == app.sub;
            spans.push(if on { Span::from(tab.to_string()).fg(if focused { FOCUS } else { Color::Gray }).bold() } else { Span::from(tab.to_string()).fg(DIM) });
            if on && count > 0 {
                spans.push(Span::from(format!(" {count}")).fg(DIM));
            }
        }
    } else {
        spans.push(Span::from(name.to_string()).bold().fg(if focused { FOCUS } else { Color::Gray }));
    }
    match plan(t).filter(|p| s == 1 && !p.slices.is_empty()) {
        Some(p) => spans.extend(progress(&p)),
        None if count > 0 && s != ACTIVITY => spans.push(Span::from(format!(" {count}")).fg(DIM)),
        None => {}
    }
    spans.push(Span::from(" "));
    Line::from(spans)
}

pub fn draw(f: &mut Frame, app: &App, t: &Ticket, area: Rect) {
    let width = (area.width * 38 / 100).clamp(36.min(area.width), 60);
    let [side, right] = Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(area);
    let facts = facts(app, t);
    let all: Vec<Vec<Line>> = (0..SECTIONS.len()).map(|s| rows(app, t, s)).collect();
    let mut heights: Vec<Constraint> = all
        .iter()
        .enumerate()
        .map(|(s, r)| match s {
            0 => Constraint::Length(facts.len() as u16 + 2),
            _ if s == app.section => Constraint::Fill(1),
            _ => Constraint::Length(r.len().clamp(1, 3) as u16 + 2),
        })
        .collect();
    if app.section == 0 {
        heights.push(Constraint::Fill(1));
    }
    let areas = Layout::vertical(heights).split(side);
    for (s, r) in all.into_iter().enumerate() {
        let focused = s == app.section;
        let block = rounded(title(app, t, s, focused, r.len()), focused);
        if s == 0 {
            let (_, color) = stage_style(&t.stage);
            let head = Line::from(Span::from(format!(" {} ", t.key)).fg(color).bold()).right_aligned();
            f.render_widget(Paragraph::new(facts.clone()).block(block.title_top(head).padding(Padding::horizontal(1))), areas[s]);
        } else if r.is_empty() {
            f.render_widget(Paragraph::new(Line::from(" none").fg(DIM)).block(block), areas[s]);
        } else {
            let hl = if focused { Style::new().bg(Color::Blue).fg(Color::Black).bold() } else { Style::new() };
            let mut state = ListState::default().with_selected(focused.then_some(app.item));
            f.render_stateful_widget(List::new(r).block(block).highlight_style(hl), areas[s], &mut state);
        }
    }
    let (name, lines) = main(app, t, app.section, app.item);
    let block = rounded(Line::from(format!(" {name} ")).fg(Color::Gray).bold(), false).padding(Padding::horizontal(1));
    let summary = Line::from(Span::from(format!(" {} ", t.summary)).fg(DIM)).right_aligned();
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((app.scroll, 0)).block(block.title_top(summary)), right);
}
