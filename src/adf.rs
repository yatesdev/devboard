use serde_json::Value;

fn node(n: &Value) -> String {
    if !n.is_object() {
        return String::new();
    }
    let kind = n["type"].as_str().unwrap_or_default();
    let kids: Vec<&Value> = n["content"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let attr = |k: &str| n["attrs"][k].as_str().unwrap_or_default().to_string();
    let inner = || kids.iter().map(|k| node(k)).collect::<String>();
    match kind {
        "text" => {
            let mut text = n["text"].as_str().unwrap_or_default().to_string();
            for m in n["marks"].as_array().into_iter().flatten() {
                text = match m["type"].as_str().unwrap_or_default() {
                    "code" => format!("`{text}`"),
                    "strong" => format!("**{text}**"),
                    "em" => format!("*{text}*"),
                    "link" => format!("[{text}]({})", m["attrs"]["href"].as_str().unwrap_or_default()),
                    _ => text,
                };
            }
            text
        }
        "bulletList" | "orderedList" => {
            let items: Vec<String> = kids
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let body = node(item);
                    let mut lines: Vec<&str> = body.split('\n').filter(|l| !l.trim().is_empty()).collect();
                    if lines.is_empty() {
                        lines.push("");
                    }
                    let mark = if kind == "orderedList" { format!("{}.", i + 1) } else { "-".into() };
                    std::iter::once(format!("{mark} {}", lines[0]))
                        .chain(lines[1..].iter().map(|l| format!("  {l}")))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .collect();
            items.join("\n") + "\n\n"
        }
        "hardBreak" => "\n".into(),
        "paragraph" => inner() + "\n\n",
        "heading" => {
            let level = n["attrs"]["level"].as_u64().unwrap_or(2) as usize;
            format!("{} {}\n\n", "#".repeat(level), inner())
        }
        "codeBlock" => format!("```{}\n{}\n```\n\n", attr("language"), inner()),
        "blockquote" => inner().trim().split('\n').map(|l| format!("> {l}\n")).collect::<String>() + "\n",
        "rule" => "---\n\n".into(),
        "inlineCard" => format!("<{}>", attr("url")),
        "blockCard" => format!("<{}>\n\n", attr("url")),
        "mention" => attr("text"),
        "emoji" => Some(attr("text")).filter(|t| !t.is_empty()).unwrap_or_else(|| attr("shortName")),
        _ => inner(),
    }
}

/// Returns the Markdown of an ADF document, with at most one blank line in a row.
pub fn markdown(doc: Option<&Value>) -> String {
    let mut out = String::new();
    for c in doc.map(node).unwrap_or_default().chars() {
        if c == '\n' && out.ends_with("\n\n") {
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}
