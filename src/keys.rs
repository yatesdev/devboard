//! The key table. The key bar and the `?` help window both come from it.
use crate::app::App;
use crate::detail::{ACTIVITY, SECTIONS};
use ratatui::crossterm::event::KeyCode;

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub key: String,
    pub code: KeyCode,
    pub desc: String,
    /// False for the keys of the current view, true for keys that work in all views.
    pub global: bool,
    /// The key text and label in the key bar, if the key shows there.
    pub bar: Option<(&'static str, &'static str)>,
}

fn bind(key: &str, code: KeyCode, desc: impl Into<String>, global: bool, bar: Option<(&'static str, &'static str)>) -> Binding {
    Binding { key: key.into(), code, desc: desc.into(), global, bar }
}

/// Returns the keys that work now, the keys of the current view first.
pub fn bindings(app: &App) -> Vec<Binding> {
    use KeyCode::*;
    let mut v = vec![];
    if app.open {
        for (i, (_, name)) in SECTIONS.iter().enumerate() {
            let d = char::from(b'1' + i as u8);
            v.push(bind(&d.to_string(), Char(d), format!("Go to {name}"), false, (i == 0).then_some(("1-6", "section"))));
        }
        v.push(bind("tab", Tab, "Next section", false, None));
        v.push(bind("shift+tab", BackTab, "Previous section", false, None));
        v.push(bind("j", Char('j'), "Next item", false, Some(("j/k", "item"))));
        v.push(bind("k", Char('k'), "Previous item", false, None));
        v.push(bind("J", Char('J'), "Scroll the panel down", false, Some(("J/K", "scroll"))));
        v.push(bind("K", Char('K'), "Scroll the panel up", false, None));
        v.push(bind("pgdn", PageDown, "Scroll the panel down a page", false, None));
        v.push(bind("pgup", PageUp, "Scroll the panel up a page", false, None));
        if app.section == ACTIVITY {
            v.push(bind("]", Char(']'), "Next tab: Activity or Comments", false, Some(("[ ]", "tab"))));
            v.push(bind("[", Char('['), "Previous tab: Activity or Comments", false, None));
        }
        match app.section {
            2 => v.push(bind("enter", Enter, "Go to the Claude session of the repo", false, Some(("enter", "session")))),
            3 => v.push(bind("enter", Enter, "Open the PR in the browser", false, Some(("enter", "open PR")))),
            5 => v.push(bind("enter", Enter, "Select the ticket, or open it in Jira", false, Some(("enter", "go")))),
            _ => {}
        }
        v.push(bind("b", Char('b'), "Back to the board", false, Some(("b", "board"))));
    } else {
        v.push(bind("h", Char('h'), "Previous column", false, Some(("h/l", "column"))));
        v.push(bind("l", Char('l'), "Next column", false, None));
        v.push(bind("j", Char('j'), "Next card", false, Some(("j/k", "card"))));
        v.push(bind("k", Char('k'), "Previous card", false, None));
        v.push(bind("enter", Enter, "Open the ticket", false, Some(("enter", "open"))));
        v.push(bind("b", Char('b'), "Open the ticket", false, None));
        let (desc, short) = if app.all { ("Show only my tickets", "only me") } else { ("Show all tickets of the board", "all") };
        v.push(bind("a", Char('a'), desc, false, Some(("a", short))));
        v.push(bind("p", Char('p'), "Next project filter (all, then each project)", false, Some(("p", "project"))));
    }
    let label = |c: char, other: &str| app.action(c).map_or(other.to_string(), |a| a.label().to_string());
    for (k, c, short, other) in [("s", 's', "start", ""), ("v", 'v', "review", ""), ("c", 'c', "coordinator", "Go to the coordinator"), ("o", 'o', "jira", "")] {
        if c == 'c' || app.action(c).is_some() {
            v.push(bind(k, Char(c), label(c, other), true, Some((k, short))));
        }
    }
    let pr = app.open && app.section == 3 && app.selected().is_some_and(|t| !t.prs.is_empty());
    if pr {
        v.push(bind("h", Char('h'), "Open the PR in Hunk", false, Some(("h", "hunk"))));
    }
    if app.selected().is_some_and(|t| t.ticket_dir.is_some()) {
        v.push(bind("e", Char('e'), "Edit PLAN.md in $EDITOR", true, Some(("e", "edit"))));
        if app.open && !pr {
            v.push(bind("h", Char('h'), "Open PLAN.md in Hunk", true, Some(("h", "hunk"))));
        }
    }
    v.push(bind("r", Char('r'), "Refresh from Jira and GitHub", true, Some(("r", "refresh"))));
    v.push(bind("C", Char('C'), "Edit config.toml in $EDITOR, then refresh", true, None));
    v.push(bind("?", Char('?'), "Keybindings", true, Some(("?", "keys"))));
    v.push(bind("q", Char('q'), if app.open { "Back to the board" } else { "Quit" }, true, Some(("q", if app.open { "back" } else { "quit" }))));
    v
}

/// Returns the bindings whose key or description has FILTER, case ignored.
pub fn filtered(app: &App, filter: &str) -> Vec<Binding> {
    let f = filter.to_lowercase();
    bindings(app).into_iter().filter(|b| b.key.to_lowercase().contains(&f) || b.desc.to_lowercase().contains(&f)).collect()
}
