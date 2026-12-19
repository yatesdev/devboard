use devboard::{acli::AcliTracker, board, config, gh::GhCodeHost};
use std::process::exit;

fn fail(code: i32, msg: &str) -> ! {
    eprintln!("devboard: {msg}");
    exit(code)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if !has("--json") {
        fail(2, "usage: devboard --json [--cached]");
    }
    let cache = config::cache_path();
    if has("--cached") {
        match std::fs::read_to_string(&cache) {
            Ok(text) => print!("{text}"),
            Err(_) => fail(3, &format!("no cache at {}", cache.display())),
        }
        return;
    }
    let cfg = config::load().unwrap_or_else(|e| fail(1, &e));
    let host = GhCodeHost { org: cfg.github.org.clone() };
    let b = board::load(&cfg, &AcliTracker, &host).unwrap_or_else(|e| fail(1, &e));
    let out = serde_json::to_string(&b).expect("board serializes");
    if let Some(dir) = cache.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&cache, &out) {
        eprintln!("devboard: cache {}: {e}", cache.display());
    }
    println!("{out}");
}
