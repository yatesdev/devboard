use crate::model::{Board, STAGES};
use std::collections::{HashMap, HashSet};

const WAITING: &str = "● waiting";

#[derive(Default, Clone)]
pub struct Snapshot {
    waiting: HashSet<String>,
    reviews: HashSet<String>,
    feedback: HashMap<String, u32>,
}

pub fn snapshot(b: &Board) -> Snapshot {
    let mut s = Snapshot::default();
    for t in &b.tickets {
        if t.marker.as_deref() == Some(WAITING) {
            s.waiting.insert(t.key.clone());
        }
        if t.stage == STAGES[2] {
            s.reviews.insert(t.key.clone());
        }
        if (t.stage == STAGES[0] || t.stage == STAGES[1]) && !t.other {
            for p in &t.prs {
                s.feedback.insert(p.url.clone(), p.changes + p.comments);
            }
        }
    }
    s
}

/// Returns (title, body) for each event between two snapshots of B's tickets.
pub fn events(old: &Snapshot, new: &Snapshot, b: &Board) -> Vec<(String, String)> {
    let mut out = vec![];
    for t in &b.tickets {
        if new.waiting.contains(&t.key) && !old.waiting.contains(&t.key) {
            out.push((format!("{}: waiting", t.key), "coordinator waits for you".into()));
        }
        if new.reviews.contains(&t.key) && !old.reviews.contains(&t.key) {
            out.push((format!("{}: review request", t.key), t.summary.clone()));
        }
        for p in &t.prs {
            let (was, now) = (old.feedback.get(&p.url).copied().unwrap_or(0), new.feedback.get(&p.url).copied().unwrap_or(0));
            if now > was {
                out.push((format!("{}: feedback", t.key), format!("{}#{}: +{}", p.repo, p.number, now - was)));
            }
        }
    }
    out
}

pub fn argv(title: &str, body: &str) -> Vec<String> {
    let script = crate::actions::bin().join("mux-herdr.sh").to_string_lossy().into_owned();
    vec!["sh".into(), script, "notify".into(), title.into(), body.into()]
}
