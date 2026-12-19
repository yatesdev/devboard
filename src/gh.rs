use crate::source::{run, Author, CodeHost, GhPr};
use serde_json::Value;

// GitHub search allows at most 5 boolean operators in one query.
const CHUNK: usize = 6;

pub struct GhCodeHost {
    pub org: String,
}

pub fn query(org: &str, keys: &[String]) -> String {
    let parts: Vec<String> = keys
        .chunks(CHUNK)
        .enumerate()
        .map(|(i, c)| {
            format!(
                "c{i}: search(query: \"org:{org} is:pr {}\", type: ISSUE, first: 100) \
                 {{nodes {{... on PullRequest {{title headRefName number url state repository {{name}} \
                 reviews(last: 50) {{nodes {{state author {{__typename login}}}}}} \
                 comments(last: 50) {{nodes {{author {{__typename login}}}}}}}}}}}}",
                c.join(" OR ")
            )
        })
        .collect();
    format!("{{viewer {{login}} {}}}", parts.join(" "))
}

fn author(v: &Value) -> Author {
    Author {
        login: v["login"].as_str().unwrap_or_default().to_string(),
        human: v["__typename"].as_str() == Some("User"),
    }
}

pub fn parse(out: &str) -> Result<(String, Vec<GhPr>), String> {
    let v: Value = serde_json::from_str(out).map_err(|e| format!("gh api graphql: bad JSON: {e}"))?;
    let data = &v["data"];
    let me = data["viewer"]["login"].as_str().unwrap_or_default().to_string();
    let mut prs = vec![];
    for (name, res) in data.as_object().into_iter().flatten() {
        if name == "viewer" {
            continue;
        }
        for n in res["nodes"].as_array().into_iter().flatten().filter(|n| n.get("number").is_some()) {
            let s = |k: &str| n[k].as_str().unwrap_or_default().to_string();
            prs.push(GhPr {
                title: s("title"),
                branch: s("headRefName"),
                number: n["number"].as_u64().unwrap_or_default(),
                url: s("url"),
                state: s("state"),
                repo: n["repository"]["name"].as_str().unwrap_or_default().to_string(),
                reviews: n["reviews"]["nodes"].as_array().into_iter().flatten()
                    .filter(|r| !r["author"].is_null())
                    .map(|r| (r["state"].as_str().unwrap_or_default().to_string(), author(&r["author"])))
                    .collect(),
                comments: n["comments"]["nodes"].as_array().into_iter().flatten()
                    .filter(|c| !c["author"].is_null())
                    .map(|c| author(&c["author"]))
                    .collect(),
            });
        }
    }
    Ok((me, prs))
}

impl CodeHost for GhCodeHost {
    fn prs(&self, keys: &[String]) -> Result<(String, Vec<GhPr>), String> {
        if keys.is_empty() {
            return Ok((String::new(), vec![]));
        }
        let q = format!("query={}", query(&self.org, keys));
        let out = run("gh", &["api", "graphql", "-f", &q]).map_err(|e| format!("{e}. Run `gh auth login`"))?;
        parse(&out)
    }
}
