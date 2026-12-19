use crate::board::has_key;
use std::path::{Path, PathBuf};

pub fn briefs_dir() -> PathBuf {
    crate::config::xdg("XDG_DATA_HOME", ".local/share").join("claude-dev-flow/briefs")
}

/// Returns the worktree of the user's own brief for KEY. The last brief in name order wins, as in `jira-status.py`.
pub fn worktree(briefs: &Path, key: &str) -> Option<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(briefs)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten().map(|f| f.path()))
        .collect();
    files.sort();
    files
        .iter()
        .rev()
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            name.ends_with(".md") && !name.starts_with("review-") && !name.ends_with(".pr.md") && !name.ends_with(".review.md") && has_key(&name, key)
        })
        .find_map(|p| {
            let text = std::fs::read_to_string(p).ok()?;
            text.lines().find_map(|l| l.strip_prefix("Worktree:").map(|w| w.trim().to_string())).filter(|w| !w.is_empty())
        })
}

#[derive(Debug, PartialEq)]
pub struct RepoLine {
    pub state: String,
    pub repo: String,
    pub last: String,
}

/// Returns the `# Repos` lines and the `Inbox read:` number of a PLAN.md.
pub fn parse_plan(text: &str) -> (Vec<RepoLine>, usize) {
    let mut repos = vec![];
    let mut read = 0;
    let mut section = "";
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("# ") {
            section = h.trim();
        } else if let Some(n) = line.strip_prefix("Inbox read:") {
            read = n.trim().parse().unwrap_or(0);
        } else if section == "Repos"
            && let Some(rest) = line.strip_prefix("- [")
            && let Some((state, fields)) = rest.split_once(']')
        {
            let f: Vec<&str> = fields.split('|').map(str::trim).collect();
            repos.push(RepoLine { state: state.into(), repo: f[0].into(), last: f.get(4).unwrap_or(&"").to_string() });
        }
    }
    (repos, read)
}

#[derive(Debug, PartialEq)]
pub struct Slice {
    pub mark: char,
    pub text: String,
    /// The 0-based line of the slice in PLAN.md.
    pub line: usize,
}

/// Returns the `N. [m] text` lines under `# Slices`.
pub fn parse_slices(text: &str) -> Vec<Slice> {
    let mut section = "";
    let mut out = vec![];
    for (line, l) in text.lines().enumerate() {
        if let Some(h) = l.strip_prefix("# ") {
            section = h.trim();
        } else if section == "Slices"
            && let Some((n, rest)) = l.split_once(". [")
            && n.chars().all(|c| c.is_ascii_digit())
            && let Some((mark, text)) = rest.split_once(']')
        {
            out.push(Slice { mark: mark.chars().next().unwrap_or(' '), text: text.trim().into(), line });
        }
    }
    out
}

/// Returns the state of a slice: `done` for `[x]`, else the state of the repo that its text starts with.
pub fn slice_state(s: &Slice, repos: &[RepoLine]) -> String {
    if s.mark == 'x' {
        return "done".into();
    }
    repos
        .iter()
        .find(|r| s.text.starts_with(&r.repo) || s.text.starts_with(&format!("{}:", base(&r.repo))))
        .map(|r| r.state.clone())
        .unwrap_or_default()
}

/// Returns (repo, type) of each inbox line after line READ.
pub fn unread(inbox: &str, read: usize) -> Vec<(String, String)> {
    inbox
        .lines()
        .skip(read)
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(4, '\t').collect();
            (f.len() == 4).then(|| (f[1].to_string(), f[2].to_string()))
        })
        .collect()
}

/// A Claude pane: its canonical cwd and its herdr `agent_status`.
pub type Pane = (PathBuf, String);

/// Returns each Claude pane. Empty when herdr is missing or fails.
pub fn panes() -> Vec<Pane> {
    let Ok(out) = crate::source::run("herdr", &["agent", "list"]) else { return vec![] };
    parse_agents(&out)
}

pub fn parse_agents(out: &str) -> Vec<Pane> {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_default();
    v["result"]["agents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["agent"] == "claude")
        .filter_map(|a| Some((canon(a["cwd"].as_str()?), a["agent_status"].as_str().unwrap_or_default().to_string())))
        .collect()
}

pub fn canon(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p.trim_end_matches('/')))
}

fn base(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// Returns the card marker. The first rule that applies wins.
pub fn marker(repos: &[RepoLine], unread: &[(String, String)], idle: bool) -> String {
    let planning = repos.iter().all(|r| r.state == "planned");
    let find = |state: &str, kind: &str| {
        repos
            .iter()
            .find(|r| r.state == state)
            .map(|r| r.repo.as_str())
            .or_else(|| unread.iter().find(|(_, t)| t == kind).map(|(r, _)| r.as_str()))
    };
    if idle && planning {
        return "● waiting".into();
    }
    if let Some(r) = find("question", "question") {
        return format!("● question ({})", base(r));
    }
    if let Some(r) = find("review", "ready") {
        return format!("● review ({})", base(r));
    }
    if repos.iter().any(|r| r.state == "working") {
        return "working".into();
    }
    if planning {
        return "planning".into();
    }
    match repos.iter().find(|r| r.state != "pr" && r.state != "merged") {
        None => "pr".into(),
        Some(r) => r.state.clone(),
    }
}

/// Returns (ticketDir, marker) of KEY, or None when it has no ticket folder.
pub fn ticket_state(tickets: &Path, key: &str, panes: &[Pane]) -> Option<(String, String)> {
    let dir = tickets.join(key);
    let plan = std::fs::read_to_string(dir.join("PLAN.md")).ok()?;
    let (repos, read) = parse_plan(&plan);
    let inbox = std::fs::read_to_string(dir.join("inbox.md")).unwrap_or_default();
    let here = canon(&dir.to_string_lossy());
    let is_idle = panes.iter().any(|(d, st)| *d == here && st == "idle");
    Some((dir.to_string_lossy().into_owned(), marker(&repos, &unread(&inbox, read), is_idle)))
}
