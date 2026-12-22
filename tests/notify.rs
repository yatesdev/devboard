use devboard::app::{App, Msg};
use devboard::model::*;
use devboard::notify::{argv, events, snapshot};

fn t(key: &str, stage: &str, marker: Option<&str>, fb: u32) -> Ticket {
    Ticket {
        stage: stage.into(), key: key.into(), summary: format!("summary {key}"), assignee: "a".into(), url: "u".into(),
        prs: vec![Pr { repo: "api".into(), number: 7, url: format!("pr/{key}"), state: "open".into(), changes: 0, comments: fb, root: None, ..Default::default() }],
        worktree: None, root: None, description: String::new(), actions: vec![], ticket_dir: None, marker: marker.map(Into::into),
        ..Default::default()
    }
}

fn board(tickets: Vec<Ticket>) -> Board {
    Board { stages: STAGES.iter().map(|s| s.to_string()).collect(), tickets, hidden: 0, repos_dir: "/r".into(), repos: vec![], warnings: vec![] }
}

#[test]
fn three_events_between_two_boards() {
    let old = board(vec![t("A-1", "In Progress", Some("working"), 1), t("A-2", "Review: mine", None, 0)]);
    let new = board(vec![
        t("A-1", "In Progress", Some("● waiting"), 1),
        t("A-2", "Review: mine", None, 2),
        t("A-3", "Review: reviewer", None, 5),
    ]);
    assert_eq!(events(&snapshot(&old), &snapshot(&new), &new), [
        ("A-1: waiting".to_string(), "coordinator waits for you".to_string()),
        ("A-2: feedback".into(), "api#7: +2".into()),
        ("A-3: review request".into(), "summary A-3".into()),
    ]);
    assert!(events(&snapshot(&new), &snapshot(&new), &new).is_empty());
    let fewer = board(vec![t("A-2", "Review: mine", None, 1)]);
    assert!(events(&snapshot(&new), &snapshot(&fewer), &fewer).is_empty(), "less feedback is no event");
}

#[test]
fn first_load_only_records() {
    let mut a = App { board: Some(board(vec![t("A-3", "Review: reviewer", None, 0)])), ..App::default() };
    a.observe(false);
    assert!(a.seen.is_none(), "the cache at start does not seed");
    a.apply(Msg::Board(Ok(board(vec![t("A-3", "Review: reviewer", None, 0)]))));
    assert!(a.seen.is_some() && a.events.is_empty());
    a.apply(Msg::Board(Err("acli: down".into())));
    a.apply(Msg::Board(Ok(board(vec![t("A-3", "Review: reviewer", None, 0), t("A-4", "Review: reviewer", None, 0)]))));
    assert_eq!(a.events, [("A-4: review request".to_string(), "summary A-4".to_string())]);
}

#[test]
fn notify_argv() {
    let v = argv("A-1: waiting", "coordinator waits for you");
    assert!(v[1].ends_with("claude-dev-flow/bin/mux-herdr.sh"));
    assert_eq!(v[2..], ["notify", "A-1: waiting", "coordinator waits for you"]);
}
