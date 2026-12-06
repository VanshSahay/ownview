use crate::json;
use std::fs;

pub fn all() -> String {
    let mut files: Vec<_> = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/labs"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let labs: Vec<String> = files
        .iter()
        .filter_map(|p| {
            let text = fs::read_to_string(p).ok()?;
            let (head, code) = text.split_once("\n---\n")?;
            let (title, about) = head.split_once('\n')?;
            let (cat, title) = title.split_once('|')?;
            let id = p.file_stem()?.to_string_lossy();
            Some(format!(
                "{{\"id\":{},\"cat\":{},\"title\":{},\"about\":{},\"code\":{}}}",
                json::s(&id),
                json::s(cat),
                json::s(title),
                json::s(about),
                json::s(code)
            ))
        })
        .collect();
    format!("[{}]", labs.join(","))
}
