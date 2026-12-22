use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub jira: Jira,
    pub github: Github,
    pub paths: Paths,
}

#[derive(Deserialize, Clone)]
pub struct Jira {
    pub reviewers_field: String,
    pub in_progress: String,
    pub review: String,
    /// The projects of the full view. Empty means the projects of my tickets.
    #[serde(default = "projects")]
    pub projects: Vec<String>,
    #[serde(default = "release")]
    pub release: String,
}

fn projects() -> Vec<String> {
    ["DATA", "API", "MLP", "DS", "UI", "DEVOPS"].map(String::from).to_vec()
}

fn release() -> String {
    "Ready for Release".into()
}

#[derive(Deserialize, Clone)]
pub struct Github {
    pub org: String,
}

#[derive(Deserialize, Clone)]
pub struct Paths {
    pub repos: String,
    pub tickets: String,
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub fn expand(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(p),
    }
}

pub fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var(var).ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(fallback))
}

pub fn config_path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("devboard/config.toml")
}

pub fn cache_path() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("devboard/board.json")
}

/// The config file with all keys, their defaults, and comments. The first run writes it.
pub const EXAMPLE: &str = include_str!("../config.example.toml");

pub fn load() -> Result<Config, String> {
    let path = config_path();
    if !path.exists() {
        let _ = path.parent().map(std::fs::create_dir_all);
        std::fs::write(&path, EXAMPLE).map_err(|e| format!("config {}: {e}", path.display()))?;
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("config {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("config {}: {e}", path.display()))
}
