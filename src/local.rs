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

#[derive(Debug, PartialEq, Default, Clone)]
pub struct RepoLine {
    pub state: String,
    pub repo: String,
    pub branch: String,
    pub wt: String,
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
            let at = |i: usize| f.get(i).unwrap_or(&"").to_string();
            repos.push(RepoLine { state: state.into(), repo: at(0), branch: at(1), wt: at(2), last: at(4) });
        }
    }
    (repos, read)
}

#[derive(Debug, PartialEq, Clone, Default)]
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

#[derive(Debug, PartialEq, Clone, Default)]
pub struct InboxLine {
    pub time: String,
    pub repo: String,
    pub kind: String,
    pub text: String,
}

/// Returns the inbox lines in file order. A line needs 4 tab-separated fields.
pub fn parse_inbox(inbox: &str) -> Vec<InboxLine> {
    inbox
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(4, '\t').collect();
            (f.len() == 4).then(|| InboxLine { time: f[0].into(), repo: f[1].into(), kind: f[2].into(), text: f[3].into() })
        })
        .collect()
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

/// The git state of a worktree against its merge-base.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Git {
    pub ahead: usize,
    pub dirty: usize,
    pub log: Vec<String>,
    pub stat: Vec<String>,
}

/// Returns the git state of WT. The merge-base comes from the `devflow-mb` file that dev-flow writes, else `origin/HEAD`.
pub fn git_state(wt: &str) -> Option<Git> {
    let git = |args: &[&str]| crate::source::run("git", &[&["-C", wt], args].concat()).ok();
    let mb_file = git(&["rev-parse", "--git-path", "devflow-mb"])?;
    let mb_path = Path::new(wt).join(mb_file.trim());
    let mb = std::fs::read_to_string(mb_path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "origin/HEAD".into());
    let lines = |s: Option<String>| s.unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
    Some(Git {
        ahead: git(&["rev-list", "--count", &format!("{mb}..HEAD")]).and_then(|s| s.trim().parse().ok()).unwrap_or(0),
        dirty: lines(git(&["status", "--porcelain"])).len(),
        log: lines(git(&["log", "--format=%h %s (%cr)", &format!("{mb}..HEAD")])),
        stat: lines(git(&["diff", "--stat", &mb])),
    })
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

pub fn base(path: &str) -> &str {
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

/// The parsed coordinator files of a ticket. The local refresh reads them, so the view does no I/O.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Local {
    pub plan: String,
    pub repos: Vec<RepoLine>,
    pub slices: Vec<Slice>,
    pub read: usize,
    pub inbox: Vec<InboxLine>,
    /// The herdr status of the Claude pane in each repo worktree, in `repos` order.
    pub agents: Vec<Option<String>>,
}

impl Local {
    pub fn parse(plan: &str, inbox: &str) -> Local {
        let (repos, read) = parse_plan(plan);
        Local { plan: plan.into(), repos, slices: parse_slices(plan), read, inbox: parse_inbox(inbox), agents: vec![] }
    }

    /// Reads DIR/PLAN.md and DIR/inbox.md. None when PLAN.md is missing.
    pub fn read(dir: &Path) -> Option<Local> {
        let plan = std::fs::read_to_string(dir.join("PLAN.md")).ok()?;
        Some(Local::parse(&plan, &std::fs::read_to_string(dir.join("inbox.md")).unwrap_or_default()))
    }

    /// The card marker. DIR is the ticket folder, where the coordinator pane runs.
    pub fn marker(&self, dir: &Path, panes: &[Pane]) -> String {
        let here = canon(&dir.to_string_lossy());
        let unread: Vec<(String, String)> = self.inbox.iter().skip(self.read).map(|l| (l.repo.clone(), l.kind.clone())).collect();
        marker(&self.repos, &unread, panes.iter().any(|(d, st)| *d == here && st == "idle"))
    }
}

/// The herdr status of the Claude pane with cwd WT, if one runs there.
pub fn agent_status(panes: &[Pane], wt: &str) -> Option<String> {
    let dir = canon(wt);
    panes.iter().find(|(d, _)| !wt.is_empty() && *d == dir).map(|(_, s)| s.clone())
}

/// Returns (ticketDir, marker) of KEY, or None when it has no ticket folder.
pub fn ticket_state(tickets: &Path, key: &str, panes: &[Pane]) -> Option<(String, String)> {
    let dir = tickets.join(key);
    let l = Local::read(&dir)?;
    Some((dir.to_string_lossy().into_owned(), l.marker(&dir, panes)))
}
