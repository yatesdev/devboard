use crate::source::{run, Comment, Issue, Me, Tracker};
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
            }
        })
        .collect())
}

pub fn parse_comments(out: &str) -> Result<Vec<Comment>, String> {
    let v: Value = serde_json::from_str(out).map_err(|e| format!("acli view: bad JSON: {e}"))?;
    Ok(v["fields"]["comment"]["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Comment {
            author: c["author"]["displayName"].as_str().unwrap_or("Unknown").to_string(),
            created: c["created"].as_str().unwrap_or_default().to_string(),
            body: Some(c["body"].clone()).filter(|b| !b.is_null()),
        })
        .collect())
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
            &["jira", "workitem", "search", "--jql", jql, "--fields", "key,summary,status,assignee,description", "--paginate", "--json"],
        )?;
        parse_search(&out)
    }

    fn comments(&self, key: &str) -> Result<Vec<Comment>, String> {
        parse_comments(&run("acli", &["jira", "workitem", "view", key, "--fields", "comment", "--json"])?)
    }
}
