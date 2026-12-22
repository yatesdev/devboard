use crate::model::{Check, PrInfo, Thread};
use crate::source::{run, Author, CodeHost, GhPr};
use serde_json::Value;

// GitHub search allows at most 5 boolean operators in one query.
const CHUNK: usize = 6;
// GitHub gives HTTP 502 for one query with about 44 keys, so each call has at most 3 searches.
const BATCH: usize = 3 * CHUNK;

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
                 comments(last: 50) {{nodes {{author {{__typename login}}}}}} \
                 isDraft reviewDecision additions deletions changedFiles \
                 reviewRequests(first: 10) {{nodes {{requestedReviewer {{... on User {{login}}}}}}}} \
                 reviewThreads(first: 50) {{nodes {{isResolved path line comments(first: 1) {{nodes {{author {{login}} body}}}}}}}} \
                 commits(last: 1) {{nodes {{commit {{statusCheckRollup {{state contexts(first: 30) \
                 {{nodes {{... on CheckRun {{name conclusion status}} ... on StatusContext {{context state}}}}}}}}}}}}}}}}}}}}",

                c.join(" OR ")
            )
        })
        .collect();
    format!("{{viewer {{login}} {}}}", parts.join(" "))
}

fn nodes(v: &Value) -> impl Iterator<Item = &Value> {
    v["nodes"].as_array().into_iter().flatten()
}

fn info(n: &Value) -> PrInfo {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let rollup = &n["commits"]["nodes"][0]["commit"]["statusCheckRollup"];
    PrInfo {
        draft: n["isDraft"].as_bool().unwrap_or(false),
        review: s(&n["reviewDecision"]),
        additions: n["additions"].as_u64().unwrap_or(0) as u32,
        deletions: n["deletions"].as_u64().unwrap_or(0) as u32,
        files: n["changedFiles"].as_u64().unwrap_or(0) as u32,
        ci: s(&rollup["state"]),
        checks: nodes(&rollup["contexts"])
            .filter(|c| c.as_object().is_some_and(|o| !o.is_empty()))
            .map(|c| Check {
                name: s(if c["name"].is_null() { &c["context"] } else { &c["name"] }),
                state: s([&c["conclusion"], &c["state"], &c["status"]].into_iter().find(|v| !v.is_null()).unwrap_or(&Value::Null)),
            })
            .collect(),
        threads: nodes(&n["reviewThreads"])
            .filter(|t| t["isResolved"] == false)
            .map(|t| {
                let c = &t["comments"]["nodes"][0];
                Thread { path: s(&t["path"]), line: t["line"].as_u64(), author: s(&c["author"]["login"]), body: s(&c["body"]) }
            })
            .collect(),
        reviewers: nodes(&n["reviewRequests"]).filter_map(|r| r["requestedReviewer"]["login"].as_str().map(str::to_string)).collect(),
    }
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
                info: info(n),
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
        let outs: Vec<Result<String, String>> = std::thread::scope(|s| {
            let calls: Vec<_> = keys
                .chunks(BATCH)
                .map(|b| s.spawn(move || run("gh", &["api", "graphql", "-f", &format!("query={}", query(&self.org, b))])))
                .collect();
            calls.into_iter().map(|c| c.join().unwrap_or_else(|_| Err("gh api: thread panicked".into()))).collect()
        });
        let (mut login, mut prs) = (String::new(), vec![]);
        for out in outs {
            let out = out.map_err(|e| if e.contains("401") { format!("{e}. Run `gh auth login`") } else { e })?;
            let (l, p) = parse(&out)?;
            login = l;
            prs.extend(p);
        }
        Ok((login, prs))
    }
}
