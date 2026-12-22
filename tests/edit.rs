use devboard::actions::{bin, edited_prompt, hunk, hunk_pr};
use devboard::app::{App, Req};
use devboard::edit::{edit, Edit};
use devboard::model::*;
use ratatui::crossterm::event::KeyCode;
use std::fs;

fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("devboard-edit-{name}-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("PLAN.md"), "# Goal\nx\n").unwrap();
    d
}

#[test]
fn unchanged_saved_and_conflict() {
    let d = folder("a");
    assert_eq!(edit(&d, "A-1", "true").unwrap(), Edit::Unchanged);

    assert_eq!(edit(&d, "A-1", "echo '# Slices' >>").unwrap(), Edit::Saved);
    assert_eq!(fs::read_to_string(d.join("PLAN.md")).unwrap(), "# Goal\nx\n# Slices\n");

    let other = d.join("PLAN.md").to_string_lossy().into_owned();
    let racing = format!("sh -c 'echo coordinator >> {other}; echo mine >> \"$1\"' sh");
    let Edit::Conflict(copy) = edit(&d, "A-1", &racing).unwrap() else { panic!("want a conflict") };
    assert_eq!(fs::read_to_string(&copy).unwrap(), "# Goal\nx\n# Slices\nmine\n", "the user's text is kept");
    assert_eq!(fs::read_to_string(d.join("PLAN.md")).unwrap(), "# Goal\nx\n# Slices\ncoordinator\n", "the coordinator's text is kept");

    assert!(edit(&d, "A-1", "false").unwrap_err().contains("exited"));
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn argv_of_e_and_h() {
    let b = bin().to_string_lossy().into_owned();
    assert_eq!(edited_prompt("/t/A-1", "A-1"), [vec!["sh".to_string(), format!("{b}/prompt.sh"), "/t/A-1".into(), "/dev-flow-coordinate A-1 plan-edited".into()]]);
    assert_eq!(hunk("/t/A-1"), [vec!["sh".to_string(), format!("{b}/mux-herdr.sh"), "split".into(), "/t/A-1".into(),
        "hunk diff 4b825dc642cb6eb9a060e54bf8d69288fbee4904 --watch -- PLAN.md".into()]]);
    assert_eq!(hunk_pr("https://g/o/r/pull/1", "/r"), [vec!["sh".to_string(), format!("{b}/mux-herdr.sh"), "split".into(), "/r".into(),
        "GH_TOKEN=${GH_TOKEN:-$(gh auth token)} hunk gh pr 'https://g/o/r/pull/1'".into()]]);
}

#[test]
fn keys_need_a_ticket_folder() {
    let t = |dir: Option<&str>| Ticket {
        stage: "In Progress".into(), key: "A-1".into(), summary: "s".into(), assignee: "a".into(), url: "u".into(), prs: vec![],
        worktree: None, root: None, description: String::new(), actions: vec![], ticket_dir: dir.map(Into::into), marker: None,
        ..Default::default()
    };
    let board = |dir| Board { stages: STAGES.iter().map(|s| s.to_string()).collect(), tickets: vec![t(dir)], hidden: 0, repos_dir: "/r".into(), repos: vec![], warnings: vec![] };
    let mut a = App { board: Some(board(None)), ..App::default() };
    assert_eq!(a.key(KeyCode::Char('e')), vec![]);
    assert!(a.error.as_deref().unwrap().contains("no ticket folder"));
    let mut a = App { board: Some(board(Some("/t/A-1"))), ..App::default() };
    assert_eq!(a.key(KeyCode::Char('e')), vec![Req::Edit("/t/A-1".into(), "A-1".into())]);
    assert_eq!(a.key(KeyCode::Char('h')), vec![], "h moves a column on the board");
    a.key(KeyCode::Enter);
    assert_eq!(a.key(KeyCode::Char('h')), vec![Req::Hunk("/t/A-1".into())]);
}
