use devboard::actions::{actions, bin, plan};
use devboard::config::*;
use devboard::model::*;

fn cfg() -> Config {
    Config {
        jira: Jira { reviewers_field: "Reviewers".into(), in_progress: "In Progress".into(), review: "Review and Test".into(), projects: vec![], release: "Ready for Release".into() },
        github: Github { org: "O".into() },
        paths: Paths { repos: "/r".into(), tickets: "/nowhere/tickets".into() },
    }
}

fn pr(repo: &str, n: u64, state: &str, cloned: bool) -> Pr {
    Pr { repo: repo.into(), number: n, url: format!("https://gh/{repo}/{n}"), state: state.into(), changes: 0, comments: 0, root: cloned.then(|| format!("/r/{repo}")), ..Default::default() }
}

fn t(key: &str, stage: &str) -> Ticket {
    Ticket {
        stage: stage.into(), key: key.into(), summary: "s".into(), assignee: "a".into(), url: format!("https://jira/{key}"),
        prs: vec![], worktree: None, root: None, description: String::new(), actions: vec![], ticket_dir: None, marker: None,
        ..Default::default()
    }
}

fn ids(t: &Ticket) -> Vec<String> {
    actions(t)
        .iter()
        .map(|a| format!("{}:{}", serde_json::to_value(a).unwrap()["kind"].as_str().unwrap(), a.id()))
        .collect()
}

#[test]
fn menus_by_stage() {
    assert_eq!(ids(&t("A-1", "In Progress")), ["link:jira", "command:start"]);
    let mut started = t("A-1", "In Progress");
    started.ticket_dir = Some("/nowhere/tickets/A-1".into());
    assert_eq!(ids(&started), ["link:jira", "command:start", "focus:coordinator"]);
    assert_eq!(actions(&started)[1].label(), "Resume coordinator");

    let mut mine = t("A-4", "Review: mine");
    assert_eq!(ids(&mine), ["link:jira", "note:feedback", "command:start"]);
    mine.worktree = Some("/r/api/.claude/worktrees/x".into());
    assert_eq!(ids(&mine), ["link:jira", "prompt:feedback", "command:start"]);

    let mut rev = t("A-2", "Review: reviewer");
    rev.prs = vec![pr("api", 7, "open", true), pr("web", 8, "open", false), pr("ui", 11, "open", true), pr("db", 12, "merged", true)];
    assert_eq!(ids(&rev), ["link:jira", "commands:review-all", "command:review-api#7", "note:review-web#8", "command:review-ui#11",
        "link:pr-api#7", "link:pr-web#8", "link:pr-ui#11", "link:pr-db#12"]);
    rev.prs = vec![pr("api", 1, "open", true), pr("web", 2, "open", false)];
    assert_eq!(ids(&rev), ["link:jira", "command:review-api#1", "note:review-web#2", "link:pr-api#1", "link:pr-web#2"]);
}

#[test]
fn json_shape_of_command() {
    let a = &actions(&t("A-1", "In Progress"))[1];
    assert_eq!(serde_json::to_value(a).unwrap(), serde_json::json!({"kind": "command", "id": "start", "label": "Start coordinator",
        "command": "dev-flow:dev-flow-coordinate", "args": "A-1", "label_ws": "A-1"}));
}

#[test]
fn argv_for_each_key() {
    let b = bin().to_string_lossy().into_owned();
    let start = &actions(&t("A-1", "In Progress"))[1];
    assert_eq!(plan(start, &cfg(), &[]).unwrap(), [
        vec!["sh".to_string(), format!("{b}/coordinate.sh"), "A-1".into(), "/nowhere/tickets".into()],
        vec!["sh".into(), format!("{b}/mux-herdr.sh"), "workspace".into(), "/nowhere/tickets/A-1".into(), "A-1".into(),
             "claude --name 'A-1' '/dev-flow:dev-flow-coordinate A-1'".into()],
    ]);
    let pane = [(std::path::PathBuf::from("/nowhere/tickets/A-1"), "idle".to_string())];
    assert_eq!(plan(start, &cfg(), &pane).unwrap(), [vec!["sh".to_string(), format!("{b}/mux-herdr.sh"), "agent".into(), "/nowhere/tickets/A-1".into()]]);

    let mut rev = t("A-2", "Review: reviewer");
    rev.prs = vec![pr("api", 7, "open", true), pr("ui", 11, "open", true)];
    let all = plan(&actions(&rev)[1], &cfg(), &[]).unwrap();
    assert_eq!(all.iter().map(|v| (v[3].as_str(), v[4].as_str())).collect::<Vec<_>>(), [("/r/api", "review-A-2-api"), ("/r/ui", "review-A-2-ui")]);
    assert_eq!(all[0][5], "claude --name 'review-A-2-api' '/dev-flow:dev-flow-pr-review https://gh/api/7 root=/r/api'");
    rev.prs.push(pr("api", 9, "open", true));
    let all = plan(&actions(&rev)[1], &cfg(), &[]).unwrap();
    assert_eq!(all.iter().map(|v| v[4].as_str()).collect::<Vec<_>>(), ["review-A-2-api-7", "review-A-2-ui", "review-A-2-api-9"]);

    let mut mine = t("A-4", "Review: mine");
    mine.worktree = Some("/w".into());
    assert_eq!(plan(&actions(&mine)[1], &cfg(), &[]).unwrap()[0][2..], ["/w".to_string(), "/dev-flow-feedback".into()]);
    assert_eq!(plan(&actions(&rev)[0], &cfg(), &[]).unwrap()[0].last().unwrap(), "https://jira/A-2");
    assert!(plan(&actions(&t("A-4", "Review: mine"))[1], &cfg(), &[]).is_err(), "a note does not run");
}
