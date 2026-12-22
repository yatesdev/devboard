use devboard::{acli, adf, board, config::*, gh, model::*, source::*};
use serde_json::json;

fn cfg(repos: &str) -> Config {
    Config {
        jira: Jira { reviewers_field: "Reviewers".into(), in_progress: "In Progress".into(), review: "Review and Test".into(), projects: vec![], release: "Ready for Release".into() },
        github: Github { org: "O".into() },
        paths: Paths { repos: repos.into(), tickets: "/t".into() },
    }
}

fn user(login: &str) -> Author {
    Author { login: login.into(), human: true }
}

fn pr(title: &str, branch: &str, repo: &str, n: u64, state: &str) -> GhPr {
    GhPr {
        title: title.into(),
        branch: branch.into(),
        number: n,
        url: format!("{repo}/{n}"),
        state: state.into(),
        repo: repo.into(),
        reviews: vec![],
        comments: vec![],
        ..Default::default()
    }
}

fn issue(key: &str, status: &str, email: &str) -> Issue {
    Issue {
        key: key.into(),
        summary: "s|x".into(),
        status: status.into(),
        assignee_email: Some(email.into()),
        assignee_name: Some(email.into()),
        description: None,
        ..Default::default()
    }
}

#[test]
fn key_match() {
    assert!(board::has_key("[UI-22] y", "UI-22"));
    assert!(!board::has_key("[UI-2247] x", "UI-22"));
    assert!(!board::has_key("f/UI-2247", "UI-22"));
    assert!(board::has_key("data-1619_emit", "DATA-1619"));
    assert!(!board::has_key("XDATA-1619", "DATA-1619"));
    assert!(!board::has_key("API-1 body mention", "DATA-1619"));
}

#[test]
fn feedback_counts() {
    let mut p = pr("t", "b", "api", 4, "OPEN");
    p.reviews = vec![("APPROVED".into(), user("a")), ("CHANGES_REQUESTED".into(), user("b")), ("COMMENTED".into(), user("me"))];
    p.comments = vec![user("c"), Author { login: "ci".into(), human: false }];
    assert_eq!(board::feedback(&p, "me"), (1, 1));
}

#[test]
fn adf_markdown() {
    let doc = json!({"type": "doc", "content": [
        {"type": "heading", "attrs": {"level": 3}, "content": [{"type": "text", "text": "Goal"}]},
        {"type": "paragraph", "content": [{"type": "text", "text": "Use "}, {"type": "text", "text": "acli", "marks": [{"type": "code"}]},
            {"type": "hardBreak"}, {"type": "text", "text": "docs", "marks": [{"type": "link", "attrs": {"href": "https://d"}}]}]},
        {"type": "bulletList", "content": [
            {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "one", "marks": [{"type": "strong"}]}]},
                {"type": "orderedList", "content": [{"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "a"}]}]}]}]},
            {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "mention", "attrs": {"text": "@Ann"}},
                {"type": "unknown", "content": [{"type": "text", "text": " kept"}]}]}]}]},
        {"type": "codeBlock", "attrs": {"language": "sql"}, "content": [{"type": "text", "text": "select 1"}]}]});
    assert_eq!(adf::markdown(Some(&doc)), "### Goal\n\nUse `acli`\n[docs](https://d)\n\n- **one**\n  1. a\n- @Ann kept\n\n```sql\nselect 1\n```");
    assert_eq!(adf::markdown(None), "");
}

#[test]
fn board_rows() {
    let tmp = std::env::temp_dir().join(format!("devboard-test-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("api/.git")).unwrap();
    std::fs::create_dir_all(tmp.join("notes")).unwrap();
    let c = cfg(tmp.to_str().unwrap());
    let issues = [
        issue("R-1", "Ready for Release", "x"),
        issue("A-2", "Review and Test", "me@x"),
        issue("A-4", "Review and Test", "y"),
        issue("A-5", "In Progress", "me@x"),
    ];
    let mut fb = pr("[A-2] fix", "b", "api", 4, "OPEN");
    fb.reviews = vec![("CHANGES_REQUESTED".into(), user("b"))];
    fb.comments = vec![user("c")];
    let prs = [fb.clone(), fb, pr("[A-2] old", "b", "api", 3, "CLOSED"), pr("x", "feature/a-2-web", "web", 1, "MERGED")];
    let b = board::build(&issues, "me@x", "x.net", "me", &prs, &c);
    std::fs::remove_dir_all(&tmp).unwrap();

    let keys: Vec<(&str, &str)> = b.tickets.iter().map(|t| (t.stage.as_str(), t.key.as_str())).collect();
    assert_eq!(keys, [("In Progress", "A-5"), ("Review: mine", "A-2"), ("Review: reviewer", "A-4"), ("Ready for Release", "R-1")]);
    assert_eq!(b.tickets[0].url, "https://x.net/browse/A-5");
    let a2 = &b.tickets[1];
    assert_eq!(a2.prs.len(), 2);
    assert_eq!(a2.prs[0], Pr { repo: "api".into(), number: 4, url: "api/4".into(), state: "open".into(), changes: 1, comments: 1, root: Some(tmp.join("api").to_string_lossy().into()), ..Default::default() });
    assert_eq!((a2.prs[1].state.as_str(), a2.prs[1].root.as_deref()), ("merged", None));
    assert_eq!(b.repos, ["api"]);
    assert_eq!(b.hidden, 0);
}

#[test]
fn json_fields_match_the_mod_types() {
    let t = Ticket {
        stage: "In Progress".into(), key: "A-1".into(), summary: "s".into(), assignee: "a".into(), url: "u".into(),
        prs: vec![], worktree: None, root: None, description: String::new(),
        actions: vec![Action::Link { id: "jira".into(), label: "Open in Jira".into(), href: "u".into() }],
        ticket_dir: None, marker: None,
        ..Default::default()
    };
    let b = Board { stages: vec![], tickets: vec![t], hidden: 0, repos_dir: "/r".into(), repos: vec![], warnings: vec![] };
    let v = serde_json::to_value(&b).unwrap();
    let keys = |o: &serde_json::Value| { let mut k: Vec<String> = o.as_object().unwrap().keys().cloned().collect(); k.sort(); k };
    assert_eq!(keys(&v), ["hidden", "repos", "reposDir", "stages", "tickets"]);
    assert_eq!(keys(&v["tickets"][0]), ["actions", "assignee", "description", "key", "prs", "root", "stage", "summary", "url", "worktree"]);
    assert_eq!(v["tickets"][0]["actions"][0], json!({"kind": "link", "id": "jira", "label": "Open in Jira", "href": "u"}));
}

#[test]
fn acli_parse() {
    let me = acli::parse_status("✓ Authenticated\n  Site: x.net\n  Email: me@x\n").unwrap();
    assert_eq!((me.email.as_str(), me.site.as_str()), ("me@x", "x.net"));
    assert!(acli::parse_search("").unwrap().is_empty());
    let rows = acli::parse_search(r#"[null, {"key": "A-1", "fields": {"summary": "s", "status": {"name": "In Progress"}, "assignee": null}}]"#).unwrap();
    assert_eq!((rows.len(), rows[0].key.as_str(), rows[0].assignee_email.is_none()), (1, "A-1", true));
}

#[test]
fn gh_query_and_parse() {
    let keys: Vec<String> = (1..=7).map(|i| format!("A-{i}")).collect();
    let q = gh::query("O", &keys);
    assert!(q.contains("c0: search(query: \"org:O is:pr A-1 OR A-2 OR A-3 OR A-4 OR A-5 OR A-6\""));
    assert!(q.contains("c1: search(query: \"org:O is:pr A-7\""));
    let out = json!({"data": {"viewer": {"login": "me"}, "c0": {"nodes": [{}, {"title": "[A-1]", "headRefName": "b", "number": 2, "url": "u",
        "state": "OPEN", "repository": {"name": "api"}, "reviews": {"nodes": [{"state": "COMMENTED", "author": null}]},
        "comments": {"nodes": [{"author": {"__typename": "Bot", "login": "ci"}}]},
        "isDraft": false, "reviewDecision": "APPROVED", "additions": 32, "deletions": 1, "changedFiles": 2,
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "ann"}}, {"requestedReviewer": {}}]},
        "reviewThreads": {"nodes": [{"isResolved": true, "path": "a.kt", "line": 1, "comments": {"nodes": [{"author": {"login": "x"}, "body": "old"}]}},
                                    {"isResolved": false, "path": "b.kt", "line": null, "comments": {"nodes": [{"author": {"login": "bob"}, "body": "why?"}]}}]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": [
            {"name": "Build", "conclusion": "SUCCESS", "status": "COMPLETED"}, {"name": "Test", "conclusion": null, "status": "IN_PROGRESS"},
            {"context": "lint", "state": "FAILURE"}, {}]}}}}]}}]}}});
    let (me, prs) = gh::parse(&out.to_string()).unwrap();
    assert_eq!((me.as_str(), prs.len(), prs[0].reviews.len(), prs[0].comments[0].human), ("me", 1, 0, false));
    let i = &prs[0].info;
    assert_eq!((i.review.as_str(), i.additions, i.deletions, i.files, i.ci.as_str(), i.reviewers.clone()), ("APPROVED", 32, 1, 2, "FAILURE", vec!["ann".to_string()]));
    let checks: Vec<(&str, &str)> = i.checks.iter().map(|c| (c.name.as_str(), c.state.as_str())).collect();
    assert_eq!(checks, [("Build", "SUCCESS"), ("Test", "IN_PROGRESS"), ("lint", "FAILURE")]);
    assert_eq!(i.threads, [Thread { path: "b.kt".into(), line: None, author: "bob".into(), body: "why?".into() }]);
}

#[test]
fn team_tickets_and_key_order() {
    let c = cfg("/nowhere");
    assert_eq!(board::team_jql(&c, &[]), None);
    assert_eq!(
        board::team_jql(&c, &["API".into(), "WEB".into()]).unwrap(),
        "project in (API, WEB) AND status in (\"In Progress\", \"Review and Test\") ORDER BY key"
    );
    let mine = [issue("A-1", "In Progress", "me@x"), issue("D-1", "Ready for Release", "y"), issue("B-1", "Review and Test", "y")];
    assert_eq!(board::projects(&c, &mine), ["A", "B"], "release tickets add no project");
    let other = |key: &str, status: &str| Issue { other: true, ..issue(key, status, "y") };
    let issues = [issue("A-1000", "In Progress", "me@x"), issue("A-999", "In Progress", "me@x"), other("A-5", "In Progress"), other("A-6", "Review and Test")];
    let b = board::build(&issues, "me@x", "x.net", "me", &[], &c);
    let keys: Vec<(&str, &str, bool)> = b.tickets.iter().map(|t| (t.stage.as_str(), t.key.as_str(), t.other)).collect();
    assert_eq!(keys, [("In Progress", "A-5", true), ("In Progress", "A-999", false), ("In Progress", "A-1000", false), ("Review: others", "A-6", true)]);
}

struct Fake;

impl Tracker for Fake {
    fn me(&self) -> Result<Me, String> {
        Ok(Me { email: "me@x".into(), site: "x.net".into() })
    }
    fn search(&self, jql: &str) -> Result<Vec<Issue>, String> {
        if jql.starts_with("project in") { Err("acli jira: timeout".into()) } else { Ok(vec![issue("A-1", "In Progress", "me@x")]) }
    }
    fn extra(&self, _: &str) -> Result<RawExtra, String> {
        Err("no".into())
    }
}

impl CodeHost for Fake {
    fn prs(&self, _: &[String]) -> Result<(String, Vec<GhPr>), String> {
        Err("gh api: HTTP 502".into())
    }
}

#[test]
fn failed_team_and_pr_searches_give_warnings() {
    let b = board::fetch(&cfg("/nowhere"), &Fake, &Fake).unwrap();
    assert_eq!(b.tickets.len(), 1);
    assert_eq!(b.warnings, ["no team tickets: acli jira: timeout", "no PRs: gh api: HTTP 502"]);
}

#[test]
fn projects_default_to_the_team_projects() {
    let c: Config = toml::from_str(
        "[jira]\nreviewers_field = \"R\"\nin_progress = \"I\"\nreview = \"V\"\n[github]\norg = \"O\"\n[paths]\nrepos = \"/r\"\ntickets = \"/t\"\n",
    )
    .unwrap();
    assert_eq!(c.jira.projects, ["DATA", "API", "MLP", "DS", "UI", "DEVOPS"]);
}

#[test]
fn example_config_parses_with_the_defaults() {
    let ex: Config = toml::from_str(EXAMPLE).unwrap();
    let min: Config = toml::from_str(
        "[jira]\nreviewers_field = \"R\"\nin_progress = \"I\"\nreview = \"V\"\n[github]\norg = \"O\"\n[paths]\nrepos = \"/r\"\ntickets = \"/t\"\n",
    )
    .unwrap();
    assert_eq!((ex.jira.projects, ex.jira.release), (min.jira.projects, min.jira.release));
}
