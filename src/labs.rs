use crate::json;
use std::{env, fs};

include!(concat!(env!("OUT_DIR"), "/labs.rs"));

pub struct Lab {
    pub id: String,
    pub cat: String,
    pub title: String,
    pub about: String,
    pub code: String,
}

fn sources() -> Vec<(String, String)> {
    let Ok(dir) = env::var("OWNVIEW_LABS") else {
        return EMBEDDED.iter().map(|(i, t)| (i.to_string(), t.to_string())).collect();
    };
    let mut files: Vec<_> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "lab"))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into(), fs::read_to_string(p).ok()?)))
        .collect()
}

pub fn list() -> Vec<Lab> {
    sources()
        .into_iter()
        .filter_map(|(id, text)| {
            let (head, code) = text.split_once("\n---\n")?;
            let (title, about) = head.split_once('\n')?;
            let (cat, title) = title.split_once('|')?;
            Some(Lab { id, cat: cat.into(), title: title.into(), about: about.into(), code: code.into() })
        })
        .collect()
}

impl Lab {
    pub fn json(&self, result: Option<&str>) -> String {
        let extra = result.map(|r| format!(",\"result\":{r}")).unwrap_or_default();
        format!(
            "{{\"id\":{},\"cat\":{},\"title\":{},\"about\":{},\"code\":{}{extra}}}",
            json::s(&self.id),
            json::s(&self.cat),
            json::s(&self.title),
            json::s(&self.about),
            json::s(&self.code)
        )
    }
}

pub fn all() -> String {
    format!("[{}]", list().iter().map(|l| l.json(None)).collect::<Vec<_>>().join(","))
}
