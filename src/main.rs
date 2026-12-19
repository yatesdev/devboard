use devboard::{acli::AcliTracker, app, board, config, gh::GhCodeHost};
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
            let c = board::comments(&AcliTracker, key).unwrap_or_else(|e| fail(1, &e));
            println!("{}", serde_json::to_string(&c).expect("comments serialize"));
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
            println!("{}", serde_json::to_string(&b).expect("board serializes"));
        }
        _ => fail(2, "usage: devboard [--json [--cached] | comments KEY]"),
    }
}
