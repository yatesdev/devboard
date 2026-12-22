use devboard::{acli::AcliTracker, actions, app, board, config, gh::GhCodeHost, local};
use std::process::exit;

fn fail(code: i32, msg: &str) -> ! {
    eprintln!("devboard: {msg}");
    exit(code)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    match args.first().map(String::as_str) {
        None => {
            let cfg = config::load().unwrap_or_else(|e| fail(1, &e));
            app::run(cfg).unwrap_or_else(|e| fail(1, &e.to_string()));
        }
        Some("comments") => {
            let key = args.get(1).unwrap_or_else(|| fail(2, "usage: devboard comments KEY"));
            let x = board::extra(&AcliTracker, key).unwrap_or_else(|e| fail(1, &e));
            println!("{}", serde_json::to_string(&x.comments).expect("comments serialize"));
        }
        Some("--json") if has("--cached") => match std::fs::read_to_string(config::cache_path()) {
            Ok(text) => print!("{text}"),
            Err(_) => fail(3, &format!("no cache at {}", config::cache_path().display())),
        },
        Some("--json") => {
            let cfg = config::load().unwrap_or_else(|e| fail(1, &e));
            let host = GhCodeHost { org: cfg.github.org.clone() };
            let b = board::load(&cfg, &AcliTracker, &host).unwrap_or_else(|e| fail(1, &e));
            if let Err(e) = board::save(&b) {
                eprintln!("devboard: {e}");
            }
            for w in &b.warnings {
                eprintln!("devboard: warning: {w}");
            }
            println!("{}", serde_json::to_string(&b).expect("board serializes"));
        }
        Some("act") => {
            let key = args.get(1).unwrap_or_else(|| fail(2, "usage: devboard act KEY [ID] [--dry-run]"));
            let (b, _) = board::cached().unwrap_or_else(|| fail(3, "no cache. Run devboard --json first"));
            let t = b.tickets.iter().find(|t| t.key.eq_ignore_ascii_case(key))
                .unwrap_or_else(|| fail(1, &format!("{key} is not on the board. Run devboard --json to refresh it")));
            let Some(id) = args.get(2).filter(|a| !a.starts_with("--")) else {
                println!("{}", serde_json::to_string(&t.actions).expect("actions serialize"));
                return;
            };
            let a = t.actions.iter().find(|a| a.id() == id).unwrap_or_else(|| {
                let ids: Vec<&str> = t.actions.iter().map(|a| a.id()).collect();
                fail(1, &format!("no action {id} on {key}. Actions: {}", ids.join(", ")))
            });
            let cfg = config::load().unwrap_or_else(|e| fail(1, &e));
            let argvs = actions::plan(a, &cfg, &local::panes()).unwrap_or_else(|e| fail(1, &e));
            if has("--dry-run") {
                argvs.iter().for_each(|v| println!("{}", v.join(" ")));
            } else {
                actions::run(&argvs).unwrap_or_else(|e| fail(1, &e));
            }
        }
        _ => fail(2, "usage: devboard [--json [--cached] | comments KEY | act KEY [ID] [--dry-run]]"),
    }
}
