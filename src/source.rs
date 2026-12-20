use serde_json::Value;

pub struct Me {
    pub email: String,
    pub site: String,
}

#[derive(Default)]
pub struct Issue {
    pub key: String,
    pub summary: String,
    pub status: String,
    pub assignee_email: Option<String>,
    pub assignee_name: Option<String>,
    pub description: Option<Value>,
    pub priority: String,
    pub issue_type: String,
    /// True for a ticket of the team search that is not in my search.
    pub other: bool,
}

#[derive(Clone, Default)]
pub struct Author {
    pub login: String,
    pub human: bool,
}

#[derive(Clone, Default)]
pub struct GhPr {
    pub title: String,
    pub branch: String,
    pub number: u64,
    pub url: String,
    pub state: String,
    pub repo: String,
    pub reviews: Vec<(String, Author)>,
    pub comments: Vec<Author>,
    pub info: crate::model::PrInfo,
}

pub struct Comment {
    pub author: String,
    pub created: String,
    pub body: Option<Value>,
}

pub struct RawExtra {
    pub comments: Vec<Comment>,
    pub updated: String,
    pub links: Vec<crate::model::Link>,
}

pub trait Tracker {
    fn me(&self) -> Result<Me, String>;
    fn search(&self, jql: &str) -> Result<Vec<Issue>, String>;
    fn extra(&self, key: &str) -> Result<RawExtra, String>;
}

pub trait CodeHost {
    /// Returns the viewer login and the PRs that the search found for the keys.
    fn prs(&self, keys: &[String]) -> Result<(String, Vec<GhPr>), String>;
}

pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}. Is it installed?"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message");
        return Err(format!("{cmd} {}: {last}", args.first().unwrap_or(&"")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
