use std::collections::HashMap;

pub struct Stmt {
    pub text: String,
    pub file: String,
    pub line: u32,
}

#[derive(Default)]
pub struct Mir {
    pub name: String,
    pub args: u32,
    pub types: HashMap<u32, String>,
    pub names: HashMap<u32, (String, String, u32)>,
    pub blocks: HashMap<u32, Vec<Stmt>>,
    pub regions: HashMap<u32, Vec<(u32, u32, u32)>>,
    pub loans: HashMap<(u32, u32), u32>,
}

pub fn num(s: &str) -> Option<u32> {
    let d: String = s.chars().take_while(char::is_ascii_digit).collect();
    d.parse().ok()
}

pub fn local(s: &str) -> Option<u32> {
    s.strip_prefix('_').and_then(num)
}

fn span(comment: &str) -> (String, u32) {
    let rest = comment.split_once(" at ").map_or("", |x| x.1);
    let mut it = rest.split(':');
    (it.next().unwrap_or("").to_string(), it.next().and_then(num).unwrap_or(0))
}

fn ranges(set: &str) -> Vec<(u32, u32, u32)> {
    set.split(", ")
        .filter_map(|i| {
            let (bb, r) = i.strip_prefix("bb")?.split_once('[')?;
            let (lo, hi) = r.trim_end_matches(']').split_once("..=").unwrap_or((r.trim_end_matches(']'), r.trim_end_matches(']')));
            Some((num(bb)?, num(lo)?, num(hi)?))
        })
        .collect()
}

pub fn parse(src: &str) -> Mir {
    let mut m = Mir::default();
    let mut cur = None;
    for raw in src.lines() {
        let l = raw.trim_start();
        if let Some(n) = l.strip_prefix("fn ") {
            let head = n.split(" -> ").next().unwrap_or(n);
            m.name = head.split('(').next().unwrap_or("").to_string();
            while head.contains(&format!("_{}: ", m.args + 1)) {
                m.args += 1;
            }
        } else if let Some(b) = l.strip_prefix("bb").and_then(|x| x.strip_suffix(": {")) {
            cur = num(b);
            m.blocks.entry(cur.unwrap_or(0)).or_default();
        } else if l == "}" && cur.is_some() {
            cur = None;
        } else if let Some(r) = l.strip_prefix("| '?").filter(|_| l.contains(" | U")) {
            if let (Some(i), Some(s)) = (num(r), l.split_once('{')) {
                m.regions.insert(i, ranges(s.1.trim_end_matches('}')));
            }
        } else if l.starts_with("| bw") && l.contains("issued at") {
            let at = l.split("issued at bb").nth(1).unwrap_or("");
            if let (Some(bb), Some(i), Some(reg)) = (num(at), at.split_once('[').and_then(|x| num(x.1)), l.split("in '?").nth(1).and_then(num)) {
                m.loans.insert((bb, i), reg);
            }
        } else if l.starts_with("//") || l.is_empty() {
        } else if let Some(b) = cur {
            let (text, c) = l.rsplit_once(" // ").unwrap_or((l, ""));
            let (file, line) = span(c);
            m.blocks.get_mut(&b).unwrap().push(Stmt { text: text.trim_end().trim_end_matches(';').to_string(), file, line });
        } else if let Some(d) = l.strip_prefix("let ") {
            let d = d.strip_prefix("mut ").unwrap_or(d);
            let (id, rest) = d.split_once(": ").unwrap_or(("", ""));
            if let Some(n) = local(id) {
                let ty = rest.split("  // ").next().unwrap_or("").trim_end().trim_end_matches(';');
                m.types.insert(n, ty.to_string());
            }
        } else if let Some(d) = l.strip_prefix("debug ") {
            let (text, c) = d.rsplit_once(" // ").unwrap_or((d, ""));
            if let Some((name, to)) = text.split_once(" => ") {
                if let Some(n) = local(to.trim_end_matches(';')).filter(|_| !to.contains('.') && !to.contains('(')) {
                    let (f, ln) = span(c);
                    m.names.insert(n, (name.to_string(), f, ln));
                }
            }
        }
    }
    m
}
