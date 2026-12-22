use serde::{Deserialize, Serialize};

/// Only the full view shows "Review: others": the review tickets of other people.
pub const STAGES: [&str; 5] = ["In Progress", "Review: mine", "Review: reviewer", "Review: others", "Ready for Release"];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub stages: Vec<String>,
    pub tickets: Vec<Ticket>,
    pub hidden: u32,
    pub repos_dir: String,
    pub repos: Vec<String>,
    /// The sources that failed in a load that still gave a board.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub stage: String,
    pub key: String,
    pub summary: String,
    pub assignee: String,
    pub url: String,
    pub prs: Vec<Pr>,
    pub worktree: Option<String>,
    pub root: Option<String>,
    pub description: String,
    pub actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub priority: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub issue_type: String,
    /// True when the ticket is not assigned to me and I am not its reviewer. Only the full view shows it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other: bool,
    #[serde(skip)]
    pub local: crate::local::Local,
}

/// A related Jira ticket. KIND is `parent`, `sub-task`, or the link name, for example `blocks` or `is blocked by`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Link {
    pub kind: String,
    pub key: String,
    pub summary: String,
    pub status: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Pr {
    pub repo: String,
    pub number: u64,
    pub url: String,
    pub state: String,
    pub changes: u32,
    pub comments: u32,
    pub root: Option<String>,
    #[serde(flatten, default)]
    pub info: PrInfo,
}

/// The PR data for the PRs section. Threads are the open review threads only.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct PrInfo {
    pub draft: bool,
    pub review: String,
    pub additions: u32,
    pub deletions: u32,
    pub files: u32,
    pub ci: String,
    pub checks: Vec<Check>,
    pub threads: Vec<Thread>,
    pub reviewers: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Check {
    pub name: String,
    pub state: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Thread {
    pub path: String,
    pub line: Option<u64>,
    pub author: String,
    pub body: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    Link { id: String, label: String, href: String },
    Command { id: String, label: String, command: String, args: String, label_ws: String },
    Commands { id: String, label: String, command: String, args: Vec<String>, label_ws: Vec<String> },
    Prompt { id: String, label: String, worktree: String, text: String },
    Focus { id: String, label: String, dir: String },
    Note { id: String, label: String },
}

impl Action {
    pub fn id(&self) -> &str {
        match self {
            Action::Link { id, .. } | Action::Command { id, .. } | Action::Commands { id, .. } => id,
            Action::Prompt { id, .. } | Action::Focus { id, .. } | Action::Note { id, .. } => id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Action::Link { label, .. } | Action::Command { label, .. } | Action::Commands { label, .. } => label,
            Action::Prompt { label, .. } | Action::Focus { label, .. } | Action::Note { label, .. } => label,
        }
    }
}

/// The ticket data that only `workitem view` gives: comments, the last update, and the related tickets.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Extra {
    pub comments: Vec<CommentView>,
    pub updated: String,
    pub links: Vec<Link>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CommentView {
    pub author: String,
    pub created: String,
    pub body: String,
}
