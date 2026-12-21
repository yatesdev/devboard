use crate::config::{expand, xdg, Config};
use crate::local::{canon, Pane};
use crate::model::{Action, Ticket, STAGES};
use std::path::PathBuf;

pub const COORDINATE: &str = "dev-flow:dev-flow-coordinate";
pub const REVIEW: &str = "dev-flow:dev-flow-pr-review";

pub fn bin() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("claude-dev-flow/bin")
}

fn s(v: &str) -> String {
    v.to_string()
}

/// Returns the actions that fit the ticket's stage, in menu order.
pub fn actions(t: &Ticket) -> Vec<Action> {
    let mut out = vec![Action::Link { id: s("jira"), label: s("Open in Jira"), href: t.url.clone() }];
    if t.stage == STAGES[1] {
        out.push(match &t.worktree {
            Some(wt) => Action::Prompt { id: s("feedback"), label: s("Address feedback"), worktree: wt.clone(), text: s("/dev-flow-feedback") },
            None => Action::Note { id: s("feedback"), label: s("Address feedback: no worktree, start work first") },
        });
    }
    if (t.stage == STAGES[0] && !t.other) || t.stage == STAGES[1] {
        let label = if t.ticket_dir.is_some() { "Resume coordinator" } else { "Start coordinator" };
        out.push(Action::Command { id: s("start"), label: s(label), command: s(COORDINATE), args: t.key.clone(), label_ws: t.key.clone() });
    }
    if let Some(dir) = &t.ticket_dir {
        out.push(Action::Focus { id: s("coordinator"), label: s("Go to coordinator"), dir: dir.clone() });
    }
    if t.stage == STAGES[2] || t.stage == STAGES[3] {
        let live: Vec<_> = t.prs.iter().filter(|p| p.state == "open").collect();
        let cloned: Vec<_> = live.iter().filter(|p| p.root.is_some()).collect();
        let ws = |p: &crate::model::Pr| match live.iter().filter(|o| o.repo == p.repo).count() {
            1 => format!("review-{}-{}", t.key, p.repo),
            _ => format!("review-{}-{}-{}", t.key, p.repo, p.number),
        };
        let args = |p: &crate::model::Pr| format!("{} root={}", p.url, p.root.clone().unwrap_or_default());
        if cloned.len() > 1 {
            out.push(Action::Commands {
                id: s("review-all"),
                label: format!("Review all PRs ({})", cloned.len()),
                command: s(REVIEW),
                args: cloned.iter().map(|p| args(p)).collect(),
                label_ws: cloned.iter().map(|p| ws(p)).collect(),
            });
        }
        for p in &live {
            let name = format!("{}#{}", p.repo, p.number);
            out.push(if p.root.is_some() {
                Action::Command { id: format!("review-{name}"), label: format!("Review {name}"), command: s(REVIEW), args: args(p), label_ws: ws(p) }
            } else {
                Action::Note { id: format!("review-{name}"), label: format!("Review {name}: repo not cloned") }
            });
        }
    }
    for p in &t.prs {
        let name = format!("{}#{}", p.repo, p.number);
        out.push(Action::Link { id: format!("pr-{name}"), label: format!("PR {name} ({})", p.state), href: p.url.clone() });
    }
    out
}

fn q(v: &str) -> String {
    format!("'{}'", v.replace('\'', r"'\''"))
}

fn sh(script: &str, args: &[String]) -> Vec<String> {
    [vec![s("sh"), bin().join(script).to_string_lossy().into_owned()], args.to_vec()].concat()
}

fn workspace(dir: &str, label: &str, prompt: &str) -> Vec<String> {
    sh("mux-herdr.sh", &[s("workspace"), s(dir), s(label), format!("claude --name {} {}", q(label), q(prompt))])
}

/// Returns the argv lists that run ACTION, in order. `coordinate.sh` prints `DIR=`, so the start of a new
/// coordinator plans its workspace in `<tickets>/<KEY>`, the folder that `coordinate.sh` makes.
pub fn plan(action: &Action, cfg: &Config, panes: &[Pane]) -> Result<Vec<Vec<String>>, String> {
    let has_pane = |dir: &str| panes.iter().any(|(d, _)| *d == canon(dir));
    Ok(match action {
        Action::Link { href, .. } => vec![vec![s("sh"), s("-c"), s(r#"command -v open >/dev/null && exec open "$0"; exec xdg-open "$0""#), href.clone()]],
        Action::Prompt { worktree, text, .. } => vec![sh("prompt.sh", &[worktree.clone(), text.clone()])],
        Action::Focus { dir, .. } => vec![sh("mux-herdr.sh", &[s("agent"), dir.clone()])],
        Action::Command { command, args, label_ws, .. } if command == COORDINATE => {
            let tickets = expand(&cfg.paths.tickets);
            let dir = tickets.join(args).to_string_lossy().into_owned();
            if has_pane(&dir) {
                vec![sh("mux-herdr.sh", &[s("agent"), dir])]
            } else {
                vec![
                    sh("coordinate.sh", &[args.clone(), tickets.to_string_lossy().into_owned()]),
                    workspace(&dir, label_ws, &format!("/{command} {args}")),
                ]
            }
        }
        Action::Command { command, args, label_ws, .. } => vec![workspace(root(args), label_ws, &format!("/{command} {args}"))],
        Action::Commands { command, args, label_ws, .. } => {
            args.iter().zip(label_ws).map(|(a, l)| workspace(root(a), l, &format!("/{command} {a}"))).collect()
        }
        Action::Note { label, .. } => return Err(label.clone()),
    })
}

pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

pub fn edited_prompt(dir: &str, key: &str) -> Vec<Vec<String>> {
    vec![sh("prompt.sh", &[s(dir), format!("/dev-flow-coordinate {key} plan-edited")])]
}

/// Opens the full plan as new lines (a diff from the empty tree), so each line takes a comment at all stages.
pub fn hunk(dir: &str) -> Vec<Vec<String>> {
    vec![sh("mux-herdr.sh", &[s("split"), s(dir), format!("hunk diff {EMPTY_TREE} --watch -- PLAN.md")])]
}

/// Shows the PR in Hunk with no checkout. Private repos need a token, so it falls back to the `gh` token.
pub fn hunk_pr(url: &str, dir: &str) -> Vec<Vec<String>> {
    vec![sh("mux-herdr.sh", &[s("split"), s(dir), format!("GH_TOKEN=${{GH_TOKEN:-$(gh auth token)}} hunk gh pr {}", q(url))])]
}

fn root(args: &str) -> &str {
    args.split_once(" root=").map_or("", |(_, r)| r)
}

/// Runs each argv in order and stops at the first error.
pub fn run(argvs: &[Vec<String>]) -> Result<(), String> {
    for argv in argvs {
        if let Some(script) = argv.get(1).filter(|a| a.starts_with(&*bin().to_string_lossy()))
            && !std::path::Path::new(script).exists()
        {
            return Err(format!("{script} is missing. Run /dev-flow-start once with dev-flow 0.4.5 or later to install it"));
        }
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        crate::source::run(&argv[0], &args)?;
    }
    Ok(())
}
