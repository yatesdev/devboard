use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Edit {
    Unchanged,
    Saved,
    /// PLAN.md changed while the editor was open. The user's text stays in this file.
    Conflict(PathBuf),
}

pub fn editor() -> String {
    ["VISUAL", "EDITOR"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|e| !e.trim().is_empty()))
        .unwrap_or_else(|| "vi".into())
}

/// Opens PATH in EDITOR and waits for it to exit.
pub fn open(path: &Path, editor: &str) -> Result<(), String> {
    let status = std::process::Command::new("sh")
        .args(["-c", &format!("{editor} \"$1\""), "sh"])
        .arg(path)
        .status()
        .map_err(|e| format!("{editor}: {e}"))?;
    if !status.success() {
        return Err(format!("{editor} exited with {status}"));
    }
    Ok(())
}

/// Edits a copy of DIR/PLAN.md in EDITOR, and copies it back only when PLAN.md did not change meanwhile.
pub fn edit(dir: &Path, key: &str, editor: &str) -> Result<Edit, String> {
    let plan = dir.join("PLAN.md");
    let before = std::fs::read_to_string(&plan).map_err(|e| format!("{}: {e}", plan.display()))?;
    let copy = std::env::temp_dir().join(format!("devboard-{key}-PLAN.md"));
    std::fs::write(&copy, &before).map_err(|e| format!("{}: {e}", copy.display()))?;
    open(&copy, editor).map_err(|e| format!("{e}. Your text is in {}", copy.display()))?;
    let after = std::fs::read_to_string(&copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    if after == before {
        let _ = std::fs::remove_file(&copy);
        return Ok(Edit::Unchanged);
    }
    if std::fs::read_to_string(&plan).ok().as_deref() != Some(before.as_str()) {
        return Ok(Edit::Conflict(copy));
    }
    std::fs::write(&plan, after).map_err(|e| format!("{}: {e}", plan.display()))?;
    let _ = std::fs::remove_file(&copy);
    Ok(Edit::Saved)
}
