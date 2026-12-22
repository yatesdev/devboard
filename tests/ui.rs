use devboard::app::{App, Fetch, Msg, Req};
use devboard::model::*;
use devboard::local::Local;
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
        prs: vec![Pr { repo: "api".into(), number: 7, url: "p".into(), state: "open".into(), changes: 1, comments: 2, root: None, ..Default::default() }],
        worktree: None,
        root: None,
        description: "# Goal\n\nDo **it**".into(),
        actions: vec![],
        ticket_dir: None,
        marker: None,
        ..Default::default()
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
            warnings: vec![],
        }),
        ..App::default()
    }
}

fn screen(app: &App) -> String {
    let mut t = Terminal::new(TestBackend::new(120, 40)).unwrap();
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
    for want in ["In Progress  1 ", "Review: mine  1 ", "Review: reviewer  1 ", "A-1", "summary of A-1", "api#7 \u{f075} 3", "q quit"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
}

#[test]
fn ticket_view_and_comments_flow() {
    let mut a = app();
    assert_eq!(a.key(KeyCode::Char('l')), vec![]);
    assert_eq!(a.selected().unwrap().key, "A-2");
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Extra("A-2".into())]);
    assert!(matches!(a.extra.get("A-2"), Some(Fetch::Loading)));
    let s = screen(&a);
    assert!(s.contains("A-2") && s.contains("summary of A-2") && s.contains("Goal") && s.contains("Do it"), "{s}");
    for want in ["[1]", "Ticket", "[2]", "Plan", "[3]", "Repos", "[4]", "PRs", "[5]", "Activity │ Comments", "[6]", "Links", "#7 api"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    assert_eq!(a.key(KeyCode::Char('5')), vec![]);
    assert_eq!(a.key(KeyCode::Char(']')), vec![]);
    let parent = Link { kind: "parent".into(), key: "P-1".into(), summary: "Epic".into(), status: "Open".into() };
    let comment = CommentView { author: "Ann".into(), created: "2026-12-18T10:04:39.447-0500".into(), body: "looks **good**".into() };
    a.apply(Msg::Extra("A-2".into(), Ok(Extra { comments: vec![comment], updated: "2026-12-18T10:04:39.447-0500".into(), links: vec![parent] })));
    let s = screen(&a);
    assert!(s.contains("Activity │ Comments 1") && s.contains("Ann · 2026-12-18 10:04") && s.contains("looks good"), "{s}");
    assert_eq!(a.key(KeyCode::Char('2')), vec![]);
    assert!(screen(&a).contains("No ticket folder"), "Plan section with no folder");
    assert_eq!(a.key(KeyCode::Char('5')), vec![], "the view data loads one time only");
    assert!(screen(&a).contains("P-1 Epic [Open]"), "parent in the Ticket section");
    a.key(KeyCode::Char('6'));
    let s = screen(&a);
    assert!(s.contains("parent        P-1 Epic"), "Links section\n{s}");
    a.loading = true;
    assert_eq!(a.key(KeyCode::Char('r')), vec![Req::Extra("A-2".into())], "no second board load while loading");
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
fn acli_view_parse() {
    let out = r#"{"fields": {"comment": {"comments": [{"author": {"displayName": "Ann"}, "created": "2026-12-18T10:04:39.447-0500",
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "hi"}]}]}}]},
        "updated": "2026-12-18T05:22:19.443-0500",
        "parent": {"key": "P-1", "fields": {"summary": "Epic", "status": {"name": "Open"}}},
        "issuelinks": [{"type": {"inward": "is blocked by", "outward": "blocks"}, "inwardIssue": {"key": "A-1", "fields": {"summary": "s", "status": {"name": "Done"}}}},
                       {"type": {"inward": "relates to", "outward": "relates to"}, "outwardIssue": {"key": "A-3", "fields": {"summary": "t", "status": {"name": "To Do"}}}}],
        "subtasks": [{"key": "A-4", "fields": {"summary": "u", "status": {"name": "Open"}}}]}}"#;
    let x = acli::parse_extra(out).unwrap();
    assert_eq!((x.comments.len(), x.comments[0].author.as_str(), x.updated.len()), (1, "Ann", 28));
    let kinds: Vec<(&str, &str, &str)> = x.links.iter().map(|l| (l.kind.as_str(), l.key.as_str(), l.status.as_str())).collect();
    assert_eq!(kinds, [("parent", "P-1", "Open"), ("is blocked by", "A-1", "Done"), ("relates to", "A-3", "To Do"), ("sub-task", "A-4", "Open")]);
    let empty = acli::parse_extra(r#"{"fields": {}}"#).unwrap();
    assert!(empty.comments.is_empty() && empty.links.is_empty());
}

#[test]
fn iso_times_from_jira_and_github() {
    let secs = |s: &str| ui::iso_age(s).unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert_eq!(secs("1970-01-02T00:00:00Z"), 86400);
    assert_eq!(secs("2026-12-18T08:42:58Z"), 1797583378);
    assert_eq!(secs("2026-12-18T03:42:58.443-0500"), 1797583378);
    assert_eq!(secs("2026-12-18T09:42:58+01:00"), 1797583378);
    assert!(ui::iso_age("bad").is_none());
}

#[test]
fn plan_section_shows_slices_and_progress() {
    let mut a = app();
    let t = &mut a.board.as_mut().unwrap().tickets[0];
    t.ticket_dir = Some("/t/A-1".into());
    t.local = Local::parse("# Goal\ng\n\n# Repos\n- [pr] /r/api | b | /w | /b | x\n\n# Slices\n1. [ ] api: first\n2. [ ] web: second\n", "");
    a.key(KeyCode::Enter);
    a.key(KeyCode::Char('2'));
    let s = screen(&a);
    for want in ["Plan 1/2", "pr", "1 api: first", "2 web: second", "PLAN.md"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
}

#[test]
fn repos_section_and_enter() {
    let mut a = app();
    let t = &mut a.board.as_mut().unwrap().tickets[0];
    t.ticket_dir = Some("/t/A-1".into());
    t.local = Local::parse("# Repos\n- [review] /r/api | feat | /w/api | /b | ready\n- [planned] /r/web | feat | /w/web | /b |\n", "");
    t.local.agents = vec![Some("idle".into()), None];
    a.git.insert("/w/api".into(), devboard::local::Git { ahead: 3, dirty: 2, log: vec!["abc123 add rule (2 hours ago)".into()], stat: vec![] });
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Extra("A-1".into()), Req::Git(vec!["/w/api".into(), "/w/web".into()])], "git is a request, not a call");
    a.key(KeyCode::Char('3'));
    let s = screen(&a);
    for want in ["api", "idle", "\u{f062}3", "\u{f067}2", "web", "no session", "api · feat", "review", "abc123 add rule", "Changes, 2 not committed"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Act(Action::Focus { id: "session".into(), label: "Go to session".into(), dir: "/w/api".into() })]);
    a.key(KeyCode::Char('j'));
    assert_eq!(a.key(KeyCode::Enter), vec![]);
    assert_eq!(a.error.as_deref(), Some("no Claude session runs in /w/web"));
}

#[test]
fn prs_section_and_card_ci() {
    let mut a = app();
    let p = &mut a.board.as_mut().unwrap().tickets[0].prs[0];
    p.info = PrInfo {
        review: "CHANGES_REQUESTED".into(),
        additions: 30,
        deletions: 10,
        files: 3,
        ci: "FAILURE".into(),
        checks: vec![Check { name: "Build".into(), state: "SUCCESS".into() }, Check { name: "Lint".into(), state: "FAILURE".into() }],
        threads: vec![Thread { path: "a.kt".into(), line: Some(4), author: "bob".into(), body: "why **this**?".into() }],
        reviewers: vec!["ann".into()],
        ..Default::default()
    };
    assert!(screen(&a).contains("api#7 \u{f00d}"), "CI mark on the card");
    a.key(KeyCode::Enter);
    a.key(KeyCode::Char('4'));
    let s = screen(&a);
    for want in ["#7 api", "+30 −10", "\u{f071} changes", "CI failure", "in 3 files", "requested  ann", "Checks 2", "\u{f00d} Lint", "Open threads 1", "a.kt:4  bob", "why this?"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Act(Action::Link { id: "pr".into(), label: "Open PR".into(), href: "p".into() })]);
    assert_eq!(a.key(KeyCode::Char('h')), vec![Req::HunkPr("p".into(), String::new())], "h in PRs opens the PR in Hunk");
}

#[test]
fn activity_tab_lists_inbox_newest_first() {
    let mut a = app();
    let t = &mut a.board.as_mut().unwrap().tickets[0];
    t.ticket_dir = Some("/t/A-1".into());
    let inbox = "2026-12-16T19:58:47Z\t/r/api\tcontract\told contract\n2026-12-16T21:05:34Z\t/r/web\tready\tSlice 1 done\nbad line\n";
    t.local = Local::parse("# Repos\n\nInbox read: 1\n", inbox);
    a.key(KeyCode::Enter);
    a.key(KeyCode::Char('5'));
    let s = screen(&a);
    let (ready, contract) = (s.find("web Slice 1 done").expect(&s), s.find("api old contract").expect(&s));
    assert!(ready < contract, "newest first\n{s}");
    assert!(s.contains("\u{f111} \u{f00c}") && s.contains("Activity 2") && s.contains(" new"), "{s}");
    a.key(KeyCode::Char(']'));
    assert!(screen(&a).contains("Loading comments"), "] switches to Comments");
}

#[test]
fn links_enter_selects_board_ticket_or_opens_jira() {
    let mut a = app();
    a.board.as_mut().unwrap().tickets[0].url = "https://j/browse/A-1".into();
    a.key(KeyCode::Enter);
    let link = |kind: &str, key: &str| Link { kind: kind.into(), key: key.into(), summary: format!("sum {key}"), status: "Open".into() };
    a.apply(Msg::Extra("A-1".into(), Ok(Extra { links: vec![link("is blocked by", "A-3"), link("relates to", "Z-9")], ..Default::default() })));
    assert!(screen(&a).contains("blocked by 1"), "blocked-by badge");
    a.key(KeyCode::Char('6'));
    let s = screen(&a);
    assert!(s.contains("is blocked by A-3 sum A-3") && s.contains("Enter selects it on the board"), "{s}");
    a.key(KeyCode::Char('j'));
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Act(Action::Link { id: "jira".into(), label: "Open Z-9".into(), href: "https://j/browse/Z-9".into() })]);
    a.key(KeyCode::Char('k'));
    assert_eq!(a.key(KeyCode::Enter), vec![Req::Extra("A-3".into())]);
    assert_eq!((a.selected().unwrap().key.as_str(), a.section, a.open), ("A-3", 0, true));
    assert!(screen(&a).contains("c coordinator"), "c always in the key bar");
    assert_eq!(a.key(KeyCode::Char('c')), vec![]);
    assert_eq!(a.error.as_deref(), Some("A-3 has no coordinator. Press s to start it"));
}

#[test]
fn markdown_autolink_shows_url_once() {
    let text = |l: &ratatui::text::Line| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>();
    let lines = ui::md("see <https://j/browse/A-1> and [docs](https://d)");
    assert_eq!(text(&lines[0]), "see https://j/browse/A-1 and docs (https://d)");
}

#[test]
fn help_window_lists_filters_and_runs_keys() {
    let mut a = app();
    a.key(KeyCode::Char('?'));
    let s = screen(&a);
    for want in ["Keybindings", "Board", "Next column", "Global", "Go to the coordinator", "Refresh from Jira and GitHub", "/ filter"] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    for c in ['/', 'c', 'o', 'l', 'u', 'm', 'n'] {
        a.key(KeyCode::Char(c));
    }
    a.key(KeyCode::Enter);
    let rows = devboard::keys::filtered(&a, &a.help.as_ref().unwrap().filter);
    assert_eq!(rows.iter().map(|b| b.desc.as_str()).collect::<Vec<_>>(), ["Previous column", "Next column"]);
    a.key(KeyCode::Char('j'));
    a.key(KeyCode::Enter);
    assert!(a.help.is_none(), "enter closes the window");
    assert_eq!(a.selected().unwrap().key, "A-2", "enter ran l, next column");
    a.key(KeyCode::Char('?'));
    a.key(KeyCode::Esc);
    assert!(a.help.is_none() && !a.quit, "esc closes only the window");
    assert!(screen(&a).contains("? keys"), "? in the key bar");
}

#[test]
fn a_toggles_the_full_board() {
    let mut a = app();
    let b = a.board.as_mut().unwrap();
    b.tickets.insert(0, Ticket { other: true, ..ticket("In Progress", "B-1") });
    b.tickets.push(Ticket { other: true, ..ticket("Review: others", "B-2") });
    let s = screen(&a);
    assert!(!s.contains("B-1") && !s.contains("Review: others") && s.contains("a all"), "{s}");
    assert_eq!(a.selected().unwrap().key, "A-1");
    a.key(KeyCode::Char('a'));
    let s = screen(&a);
    assert!(s.contains("B-1") && s.contains("Review: others  1 ") && s.contains("a only me"), "{s}");
    assert_eq!(a.selected().unwrap().key, "A-1", "the selection stays on the same ticket");
    a.key(KeyCode::Char('l'));
    assert_eq!(a.selected().unwrap().key, "A-2", "l moves to the review slot, mine first");
    a.key(KeyCode::Char('j'));
    a.key(KeyCode::Char('j'));
    assert_eq!(a.selected().unwrap().key, "B-2", "j moves down the stacked review stages");
    a.key(KeyCode::Char('k'));
    assert_eq!(a.selected().unwrap().key, "A-3");
    a.key(KeyCode::Char('j'));
    a.key(KeyCode::Char('a'));
    assert_eq!((a.col, a.selected().unwrap().key.as_str()), (2, "A-3"), "a hidden column moves the selection into the view");
}

#[test]
fn ready_for_release_lists_one_card_for_each_repo() {
    let pr = |repo: &str, n| Pr { repo: repo.into(), number: n, url: "p".into(), state: "merged".into(), ..Default::default() };
    let mut a = app();
    let b = a.board.as_mut().unwrap();
    b.tickets.push(Ticket { prs: vec![pr("api", 9), pr("web", 10)], ..ticket("Ready for Release", "R-1") });
    b.tickets.push(Ticket { prs: vec![pr("api", 11)], ..ticket("Ready for Release", "R-2") });
    b.tickets.push(Ticket { prs: vec![], ..ticket("Ready for Release", "R-3") });
    let cards: Vec<(&str, &str)> = a.cards(3).into_iter().map(|(r, t)| (r, t.key.as_str())).collect();
    assert_eq!(cards, [("(no PR)", "R-3"), ("api", "R-1"), ("api", "R-2"), ("web", "R-1")]);
    let s = screen(&a);
    for want in ["Ready for Release  3 ", " web "] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
}

#[test]
fn board_warnings_show_in_the_key_bar() {
    let mut a = app();
    a.board.as_mut().unwrap().warnings = vec!["no PRs: gh api: HTTP 502".into()];
    let s = screen(&a);
    assert!(s.contains("\u{f071} no PRs: gh api: HTTP 502"), "{s}");
}

#[test]
fn p_steps_through_the_project_filters() {
    let mut a = app();
    a.board.as_mut().unwrap().tickets.push(ticket("Review: mine", "B-1"));
    assert_eq!(a.projects(), ["A", "B"]);
    a.key(KeyCode::Char('l'));
    a.key(KeyCode::Char('p'));
    assert_eq!((a.project.as_deref(), a.column(1).len()), (Some("A"), 1));
    a.key(KeyCode::Char('p'));
    assert_eq!((a.project.as_deref(), a.selected().unwrap().key.as_str()), (Some("B"), "B-1"));
    assert!(screen(&a).contains("\u{f0b0} B"));
    a.key(KeyCode::Char('p'));
    assert_eq!((a.project.as_deref(), a.column(1).len()), (None, 2));
}

#[test]
fn shift_c_edits_the_config() {
    let mut a = app();
    assert_eq!(a.key(KeyCode::Char('C')), [Req::Config]);
    a.open = true;
    assert_eq!(a.key(KeyCode::Char('C')), [Req::Config]);
}
