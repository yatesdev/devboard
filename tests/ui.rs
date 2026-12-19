use devboard::app::{App, Comments, Msg, Req};
use devboard::model::*;
use devboard::{acli, ui};
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::KeyCode;
use ratatui::Terminal;

fn ticket(stage: &str, key: &str) -> Ticket {
    Ticket {
        stage: stage.into(),
        key: key.into(),
        summary: format!("summary of {key}"),
        assignee: "me".into(),
        url: "u".into(),
        prs: vec![Pr { repo: "api".into(), number: 7, url: "p".into(), state: "open".into(), changes: 1, comments: 2, root: None }],
        worktree: None,
        root: None,
        description: "# Goal\n\nDo **it**".into(),
        actions: vec![],
        ticket_dir: None,
        marker: None,
    }
}

fn app() -> App {
    App {
        board: Some(Board {
            stages: STAGES.iter().map(|s| s.to_string()).collect(),
            tickets: vec![ticket("In Progress", "A-1"), ticket("Review: mine", "A-2"), ticket("Review: reviewer", "A-3")],
            hidden: 0,
            repos_dir: "/r".into(),
            repos: vec![],
        }),
        ..App::default()
    }
}

fn screen(app: &App) -> String {
    let mut t = Terminal::new(TestBackend::new(120, 20)).unwrap();
    t.draw(|f| ui::draw(f, app)).unwrap();
    let buf = t.backend().buffer().clone();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn board_shows_three_columns_and_cards() {
    let s = screen(&app());
    for want in ["In Progress  1", "Review: mine  1", "Review: reviewer  1", "A-1", "summary of A-1", "api#7 \u{f075} 3", "q quit"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
}

#[test]
fn ticket_view_and_comments_flow() {
    let mut a = app();
    assert_eq!(a.key(KeyCode::Char('l')), vec![]);
    assert_eq!(a.selected().unwrap().key, "A-2");
    assert_eq!(a.key(KeyCode::Enter), vec![]);
    let s = screen(&a);
    assert!(s.contains("A-2 summary of A-2") && s.contains("Goal") && s.contains("Do it"), "{s}");
    assert_eq!(a.key(KeyCode::Tab), vec![Req::Comments("A-2".into())]);
    assert!(matches!(a.comments.get("A-2"), Some(Comments::Loading)));
    a.apply(Msg::Comments("A-2".into(), Ok(vec![CommentView { author: "Ann".into(), created: "2026-12-18T10:04:39.447-0500".into(), body: "looks **good**".into() }])));
    let s = screen(&a);
    assert!(s.contains("Comments 1") && s.contains("Ann · 2026-12-18 10:04") && s.contains("looks good"), "{s}");
    assert_eq!(a.key(KeyCode::Tab), vec![]);
    assert!(screen(&a).contains("No ticket folder"), "Plan tab with no folder");
    assert_eq!(a.key(KeyCode::Tab), vec![]);
    assert_eq!(a.key(KeyCode::Tab), vec![], "comments load one time only");
    a.loading = true;
    assert_eq!(a.key(KeyCode::Char('r')), vec![Req::Comments("A-2".into())], "no second board load while loading");
    a.key(KeyCode::Char('b'));
    assert!(!a.open && !a.quit);
    a.key(KeyCode::Char('b'));
    assert!(a.open);
    a.key(KeyCode::Esc);
    assert!(!a.open && !a.quit);
    a.key(KeyCode::Char('q'));
    assert!(a.quit);
}

#[test]
fn acli_comments_parse() {
    let out = r#"{"fields": {"comment": {"comments": [{"author": {"displayName": "Ann"}, "created": "2026-12-18T10:04:39.447-0500",
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "hi"}]}]}}]}}}"#;
    let c = acli::parse_comments(out).unwrap();
    assert_eq!((c.len(), c[0].author.as_str(), c[0].created.len()), (1, "Ann", 28));
    assert!(acli::parse_comments(r#"{"fields": {}}"#).unwrap().is_empty());
}
