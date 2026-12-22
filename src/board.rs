use crate::adf;
use crate::config::{expand, Config};
use crate::model::{Action, Board, CommentView, Extra, Pr, Ticket, STAGES};
use crate::source::{CodeHost, GhPr, Issue, Tracker};
use std::path::Path;

/// True when KEY is in TEXT, case ignored, with no letter or digit before it and no digit after it.
pub fn has_key(text: &str, key: &str) -> bool {
    let (t, k) = (text.to_ascii_uppercase(), key.to_ascii_uppercase());
    t.match_indices(&k).any(|(i, _)| {
        let before = t[..i].chars().next_back();
        let after = t[i + k.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric()) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// Returns (changes requested, other reviews and comments) from humans other than ME. Approvals are ignored.
pub fn feedback(pr: &GhPr, me: &str) -> (u32, u32) {
    let human = |a: &crate::source::Author| a.human && a.login != me;
    let reviews: Vec<&str> = pr.reviews.iter().filter(|(s, a)| human(a) && s != "APPROVED").map(|(s, _)| s.as_str()).collect();
    let changes = reviews.iter().filter(|s| **s == "CHANGES_REQUESTED").count() as u32;
    let comments = pr.comments.iter().filter(|a| human(a)).count() as u32;
    (changes, reviews.len() as u32 - changes + comments)
}

pub fn stage(issue: &Issue, email: &str, cfg: &Config) -> Option<&'static str> {
    if issue.status == cfg.jira.in_progress {
        Some(STAGES[0])
    } else if issue.status == cfg.jira.review {
        Some(if issue.other { STAGES[3] } else if issue.assignee_email.as_deref() == Some(email) { STAGES[1] } else { STAGES[2] })
    } else if issue.status == cfg.jira.release {
        Some(STAGES[4])
    } else {
        None
    }
}

pub fn jql(cfg: &Config) -> String {
    format!(
        "(status = \"{}\" AND assignee = currentUser()) OR (status = \"{}\" AND (assignee = currentUser() OR {} = currentUser())) OR status = \"{}\" ORDER BY key",
        cfg.jira.in_progress, cfg.jira.review, cfg.jira.reviewers_field, cfg.jira.release
    )
}

/// The JQL of the full view: all tickets in the board statuses of PROJECTS. None if PROJECTS is empty.
pub fn team_jql(cfg: &Config, projects: &[String]) -> Option<String> {
    (!projects.is_empty()).then(|| {
        format!(
            "project in ({}) AND status in (\"{}\", \"{}\") ORDER BY key",
            projects.join(", "),
            cfg.jira.in_progress,
            cfg.jira.review
        )
    })
}

/// The projects of the full view: `jira.projects`, else the projects of my tickets. Release tickets are not mine.
pub fn projects(cfg: &Config, issues: &[Issue]) -> Vec<String> {
    if !cfg.jira.projects.is_empty() {
        return cfg.jira.projects.clone();
    }
    let mut out: Vec<String> = issues
        .iter()
        .filter(|i| i.status != cfg.jira.release)
        .filter_map(|i| i.key.rsplit_once('-'))
        .map(|(p, _)| p.to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Sorts `API-999` before `API-1000`: by project, then by number.
pub fn key_order(key: &str) -> (&str, u64) {
    match key.rsplit_once('-') {
        Some((p, n)) => (p, n.parse().unwrap_or(0)),
        None => (key, 0),
    }
}

fn checkout(repos: &Path, repo: &str) -> Option<String> {
    let dir = repos.join(repo);
    dir.join(".git").exists().then(|| dir.to_string_lossy().into_owned())
}

pub fn build(issues: &[Issue], email: &str, site: &str, me: &str, prs: &[GhPr], cfg: &Config) -> Board {
    let repos_dir = expand(&cfg.paths.repos);
    let mut tickets: Vec<Ticket> = issues
        .iter()
        .filter_map(|i| {
            let st = stage(i, email, cfg)?;
            let mut mine: Vec<&GhPr> = prs
                .iter()
                .filter(|p| p.state != "CLOSED" && (has_key(&p.title, &i.key) || has_key(&p.branch, &i.key)))
                .collect();
            mine.sort_by(|a, b| (&a.repo, a.number).cmp(&(&b.repo, b.number)));
            mine.dedup_by(|a, b| a.url == b.url);
            let url = format!("https://{site}/browse/{}", i.key);
            Some(Ticket {
                stage: st.into(),
                key: i.key.clone(),
                summary: i.summary.clone(),
                assignee: i.assignee_name.clone().unwrap_or_else(|| "Unassigned".into()),
                prs: mine
                    .iter()
                    .map(|p| {
                        let (changes, comments) = if p.state == "OPEN" { feedback(p, me) } else { (0, 0) };
                        Pr {
                            repo: p.repo.clone(),
                            number: p.number,
                            url: p.url.clone(),
                            state: p.state.to_lowercase(),
                            changes,
                            comments,
                            root: checkout(&repos_dir, &p.repo),
                            info: p.info.clone(),
                        }
                    })
                    .collect(),
                worktree: None,
                root: None,
                description: adf::markdown(i.description.as_ref()),
                actions: vec![Action::Link { id: "jira".into(), label: "Open in Jira".into(), href: url.clone() }],
                url,
                ticket_dir: None,
                marker: None,
                priority: i.priority.clone(),
                issue_type: i.issue_type.clone(),
                other: i.other,
                local: Default::default(),
            })
        })
        .collect();
    tickets.sort_by(|a, b| {
        let idx = |s: &str| STAGES.iter().position(|x| *x == s);
        (idx(&a.stage), key_order(&a.key)).cmp(&(idx(&b.stage), key_order(&b.key)))
    });
    let mut repos: Vec<String> = std::fs::read_dir(&repos_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(".git").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    repos.sort();
    Board {
        stages: STAGES.iter().map(|s| s.to_string()).collect(),
        tickets,
        hidden: 0,
        repos_dir: repos_dir.to_string_lossy().into_owned(),
        repos,
        warnings: vec![],
    }
}

pub fn load(cfg: &Config, tracker: &dyn Tracker, host: &dyn CodeHost) -> Result<Board, String> {
    let mut b = fetch(cfg, tracker, host)?;
    local(&mut b, cfg, &crate::local::briefs_dir(), &crate::local::panes());
    Ok(b)
}

/// The board from the tracker and the code host. Only my own search is necessary: a failed team search or PR search gives a warning.
pub fn fetch(cfg: &Config, tracker: &dyn Tracker, host: &dyn CodeHost) -> Result<Board, String> {
    let me = tracker.me()?;
    let mut issues = tracker.search(&jql(cfg))?;
    let mut warnings = vec![];
    if let Some(q) = team_jql(cfg, &projects(cfg, &issues)) {
        match tracker.search(&q) {
            Ok(team) => {
                let mine: std::collections::HashSet<String> = issues.iter().map(|i| i.key.clone()).collect();
                issues.extend(team.into_iter().filter(|i| !mine.contains(&i.key)).map(|i| Issue { other: true, ..i }));
            }
            Err(e) => warnings.push(format!("no team tickets: {e}")),
        }
    }
    let keys: Vec<String> = issues.iter().map(|i| i.key.clone()).collect();
    let (login, prs) = host.prs(&keys).unwrap_or_else(|e| {
        warnings.push(format!("no PRs: {e}"));
        Default::default()
    });
    Ok(Board { warnings, ..build(&issues, &me.email, &me.site, &login, &prs, cfg) })
}

/// Fills the local state of each ticket: worktree, root, ticket folder, and marker. No network call.
pub fn local(b: &mut Board, cfg: &Config, briefs: &Path, panes: &[crate::local::Pane]) {
    let tickets = expand(&cfg.paths.tickets);
    for t in &mut b.tickets {
        t.worktree = crate::local::worktree(briefs, &t.key);
        t.root = t
            .worktree
            .as_deref()
            .and_then(|w| w.split_once("/.claude/worktrees/").map(|(r, _)| r.to_string()))
            .or_else(|| t.prs.iter().find_map(|p| p.root.clone()));
        let dir = tickets.join(&t.key);
        let read = crate::local::Local::read(&dir);
        (t.ticket_dir, t.marker) = read.as_ref().map(|l| (dir.to_string_lossy().into_owned(), l.marker(&dir, panes))).unzip();
        let mut l = read.unwrap_or_default();
        if l.repos.is_empty()
            && let Some(w) = &t.worktree
        {
            l.repos = vec![crate::local::RepoLine { repo: t.root.clone().unwrap_or_default(), wt: w.clone(), ..Default::default() }];
        }
        l.agents = l.repos.iter().map(|r| crate::local::agent_status(panes, &r.wt)).collect();
        t.local = l;
        t.actions = crate::actions::actions(t);
    }
}

pub fn extra(tracker: &dyn Tracker, key: &str) -> Result<Extra, String> {
    let raw = tracker.extra(key)?;
    Ok(Extra {
        comments: raw.comments.into_iter().map(|c| CommentView { author: c.author, created: c.created, body: adf::markdown(c.body.as_ref()) }).collect(),
        updated: raw.updated,
        links: raw.links,
    })
}

pub fn save(b: &Board) -> Result<(), String> {
    let path = crate::config::cache_path();
    let out = serde_json::to_string(b).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, out).map_err(|e| format!("cache {}: {e}", path.display()))
}

/// Returns the cached board and the time of its last write.
pub fn cached() -> Option<(Board, std::time::SystemTime)> {
    let path = crate::config::cache_path();
    let board = Board { warnings: vec![], ..serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()? };
    Some((board, std::fs::metadata(&path).ok()?.modified().ok()?))
}
