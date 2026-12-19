use devboard::local::*;
use std::fs;

fn repos(states: &[&str]) -> Vec<RepoLine> {
    states.iter().map(|s| RepoLine { state: s.to_string(), repo: "/r/api".into(), last: String::new() }).collect()
}

#[test]
fn markers() {
    let q = vec![("/r/web".to_string(), "question".to_string())];
    let ready = vec![("/r/web/".to_string(), "ready".to_string())];
    assert_eq!(marker(&[], &[], true), "● waiting");
    assert_eq!(marker(&repos(&["planned"]), &[], true), "● waiting");
    assert_eq!(marker(&repos(&["working"]), &[], true), "working", "idle while repos work is not waiting");
    assert_eq!(marker(&repos(&["working", "question"]), &[], false), "● question (api)");
    assert_eq!(marker(&repos(&["working"]), &q, false), "● question (web)");
    assert_eq!(marker(&repos(&["working"]), &ready, false), "● review (web)");
    assert_eq!(marker(&repos(&["review", "pr"]), &[], false), "● review (api)");
    assert_eq!(marker(&repos(&["planned"]), &[], false), "planning");
    assert_eq!(marker(&[], &[], false), "planning");
    assert_eq!(marker(&repos(&["pr", "merged"]), &[], false), "pr");
    assert_eq!(marker(&repos(&["pr", "done"]), &[], false), "done");
}

#[test]
fn plan_and_inbox() {
    let plan = "# Goal\nx\n\n# Repos\n- [pr] /r/platform-api | b | /wt | /brief | https://pr/1\n- [planned] /r/web | b2 | | |\n\n# Slices\n- [x] not a repo\n\nInbox read: 1\n";
    let (r, read) = parse_plan(plan);
    assert_eq!(read, 1);
    assert_eq!(r, vec![
        RepoLine { state: "pr".into(), repo: "/r/platform-api".into(), last: "https://pr/1".into() },
        RepoLine { state: "planned".into(), repo: "/r/web".into(), last: String::new() },
    ]);
    let inbox = "t1\t/r/api\tready\tdone\nt2\t/r/web\tquestion\twhich one?\tmore\nbad line\n";
    assert_eq!(unread(inbox, 1), vec![("/r/web".to_string(), "question".to_string())]);
}

#[test]
fn herdr_idle() {
    let out = r#"{"result":{"agents":[{"agent":"claude","agent_status":"idle","cwd":"/nowhere/a/"},
        {"agent":"claude","agent_status":"working","cwd":"/nowhere/b"},{"agent":"codex","agent_status":"idle","cwd":"/nowhere/c"}]}}"#;
    let p = std::path::PathBuf::from;
    assert_eq!(parse_agents(out), vec![(p("/nowhere/a"), "idle".to_string()), (p("/nowhere/b"), "working".to_string())]);
    assert!(parse_agents("not json").is_empty());
}

#[test]
fn briefs_and_ticket_folder() {
    let tmp = std::env::temp_dir().join(format!("devboard-local-{}", std::process::id()));
    let b = tmp.join("briefs/api-1");
    fs::create_dir_all(&b).unwrap();
    fs::write(b.join("feature-A-5-x.md"), "Profile: p\nWorktree: /r/api/.claude/worktrees/feature-A-5-x\n").unwrap();
    fs::write(b.join("review-A-5-y.md"), "Worktree: /no\n").unwrap();
    fs::write(b.join("feature-A-5-x.pr.md"), "Worktree: /no\n").unwrap();
    fs::write(b.join("A-50.md"), "Worktree: /no\n").unwrap();
    assert_eq!(worktree(&tmp.join("briefs"), "A-5").as_deref(), Some("/r/api/.claude/worktrees/feature-A-5-x"));
    assert_eq!(worktree(&tmp.join("briefs"), "A-6"), None);

    let t = tmp.join("tickets/A-5");
    fs::create_dir_all(&t).unwrap();
    fs::write(t.join("PLAN.md"), "# Repos\n- [planned] /r/api | b | | |\n\nInbox read: 0\n").unwrap();
    let dir = t.to_string_lossy().into_owned();
    assert_eq!(ticket_state(&tmp.join("tickets"), "A-5", &[]), Some((dir.clone(), "planning".into())));
    assert_eq!(ticket_state(&tmp.join("tickets"), "A-5", &[(canon(&dir), "idle".to_string())]), Some((dir, "● waiting".into())));
    assert_eq!(ticket_state(&tmp.join("tickets"), "A-6", &[]), None);
    fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn slices_and_their_state() {
    let plan = "# Repos\n- [pr] /r/api | b | /w | /b | x\n- [working] /r/web | b | /w | /b | x\n\n# Slices\n1. [ ] /r/api: first\n   - detail\n2. [ ] web: second\n3. [x] other: third\n4. [ ] docs: fourth\n\n# Handoff\n1. [ ] not a slice\n";
    let (repos, _) = parse_plan(plan);
    let s = parse_slices(plan);
    assert_eq!(s.iter().map(|s| (s.mark, s.line)).collect::<Vec<_>>(), [(' ', 5), (' ', 7), ('x', 8), (' ', 9)]);
    assert_eq!(s[1].text, "web: second");
    let states: Vec<String> = s.iter().map(|s| slice_state(s, &repos)).collect();
    assert_eq!(states, ["pr", "working", "done", ""]);
}
