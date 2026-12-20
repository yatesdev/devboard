use crate::source::{run, Comment, Issue, Me, RawExtra, Tracker};
use serde_json::Value;

pub struct AcliTracker;

pub fn parse_status(out: &str) -> Option<Me> {
    let field = |name: &str| {
        out.lines()
            .find_map(|l| l.trim().strip_prefix(name).map(|v| v.trim().to_string()))
            .filter(|v| !v.is_empty())
    };
    Some(Me { email: field("Email:")?, site: field("Site:")? })
}

pub fn parse_search(out: &str) -> Result<Vec<Issue>, String> {
    if out.trim().is_empty() {
        return Ok(vec![]);
    }
    let rows: Vec<Value> = serde_json::from_str(out).map_err(|e| format!("acli search: bad JSON: {e}"))?;
    Ok(rows
        .into_iter()
        .filter(|r| !r.is_null())
        .map(|r| {
            let f = &r["fields"];
            let s = |v: &Value| v.as_str().map(str::to_string);
            Issue {
                key: s(&r["key"]).unwrap_or_default(),
                summary: s(&f["summary"]).unwrap_or_default(),
                status: s(&f["status"]["name"]).unwrap_or_default(),
                assignee_email: s(&f["assignee"]["emailAddress"]),
                assignee_name: s(&f["assignee"]["displayName"]),
                description: Some(f["description"].clone()).filter(|d| !d.is_null()),
                priority: s(&f["priority"]["name"]).unwrap_or_default(),
                issue_type: s(&f["issuetype"]["name"]).unwrap_or_default(),
                other: false,
            }
        })
        .collect())
}

/// A related ticket from an issue JSON value with `fields.summary` and `fields.status`.
fn link(kind: &str, issue: &Value) -> crate::model::Link {
    let f = &issue["fields"];
    crate::model::Link {
        kind: kind.into(),
        key: issue["key"].as_str().unwrap_or_default().into(),
        summary: f["summary"].as_str().unwrap_or_default().into(),
        status: f["status"]["name"].as_str().unwrap_or_default().into(),
    }
}

/// Parses `workitem view --fields comment,updated,parent,issuelinks,subtasks --json`.
pub fn parse_extra(out: &str) -> Result<RawExtra, String> {
    let v: Value = serde_json::from_str(out).map_err(|e| format!("acli view: bad JSON: {e}"))?;
    let f = &v["fields"];
    let list = |k: &str| f[k].as_array().cloned().unwrap_or_default();
    let mut links: Vec<_> = f.get("parent").filter(|p| !p.is_null()).map(|p| link("parent", p)).into_iter().collect();
    for l in list("issuelinks") {
        match (&l["outwardIssue"], &l["inwardIssue"]) {
            (o, _) if !o.is_null() => links.push(link(l["type"]["outward"].as_str().unwrap_or("links"), o)),
            (_, i) if !i.is_null() => links.push(link(l["type"]["inward"].as_str().unwrap_or("links"), i)),
            _ => {}
        }
    }
    links.extend(list("subtasks").iter().map(|s| link("sub-task", s)));
    Ok(RawExtra { comments: parse_comments(f), updated: f["updated"].as_str().unwrap_or_default().into(), links })
}

fn parse_comments(f: &Value) -> Vec<Comment> {
    f["comment"]["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Comment {
            author: c["author"]["displayName"].as_str().unwrap_or("Unknown").to_string(),
            created: c["created"].as_str().unwrap_or_default().to_string(),
            body: Some(c["body"].clone()).filter(|b| !b.is_null()),
        })
        .collect()
}

impl Tracker for AcliTracker {
    fn me(&self) -> Result<Me, String> {
        let out = run("acli", &["jira", "auth", "status"])
            .map_err(|e| format!("{e}. Run `acli jira auth login`"))?;
        parse_status(&out).ok_or_else(|| "acli: no Email or Site in `acli jira auth status`. Run `acli jira auth login`".into())
    }

    fn search(&self, jql: &str) -> Result<Vec<Issue>, String> {
        let out = run(
            "acli",
            &["jira", "workitem", "search", "--jql", jql, "--fields", "key,summary,status,assignee,description,priority,issuetype", "--paginate", "--json"],
        )?;
        parse_search(&out)
    }

    fn extra(&self, key: &str) -> Result<RawExtra, String> {
        parse_extra(&run("acli", &["jira", "workitem", "view", key, "--fields", "comment,updated,parent,issuelinks,subtasks", "--json"])?)
    }
}
