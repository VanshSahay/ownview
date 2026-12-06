use crate::{
    json,
    mir::{self, Mir},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub static PRELOAD: std::sync::OnceLock<String> = std::sync::OnceLock::new();

type Ev = (&'static str, String, String, u32);

pub struct Fun {
    pub name: String,
    pub file: String,
    pub line: u32,
    pub events: Vec<Ev>,
}

pub struct Report {
    pub fns: Vec<Fun>,
    pub files: Vec<(String, String)>,
}

fn user(f: &str) -> bool {
    !f.is_empty() && !f.starts_with('/')
}

fn targets(t: &str) -> Vec<u32> {
    let p: Vec<&str> = t.split("bb").collect();
    (1..p.len()).filter(|&i| !p[i - 1].ends_with("unwind: ")).filter_map(|i| mir::num(p[i])).collect()
}

fn first_line(m: &Mir, bb: u32) -> u32 {
    m.blocks[&bb].iter().find(|s| user(&s.file)).map_or(u32::MAX, |s| s.line)
}

fn returning(m: &Mir) -> HashSet<u32> {
    let last = |b: &u32| m.blocks[b].last().map_or("", |s| s.text.as_str()).to_string();
    let mut ok: HashSet<u32> = m.blocks.keys().filter(|b| last(b) == "return").copied().collect();
    while let Some(b) = m.blocks.keys().find(|b| !ok.contains(b) && targets(&last(b)).iter().any(|t| ok.contains(t))) {
        ok.insert(*b);
    }
    ok
}

fn walk(m: &Mir) -> Vec<(u32, u32)> {
    let ok = returning(m);
    let (mut path, mut seen, mut start, mut alt, mut next) = (vec![], HashSet::new(), HashMap::new(), vec![], Some(0));
    while let Some(b) = next {
        seen.insert(b);
        start.insert(b, path.len());
        let st = &m.blocks[&b];
        path.extend((0..st.len() as u32).map(|i| (b, i)));
        let all: Vec<u32> = targets(st.last().map_or("", |s| s.text.as_str())).into_iter().filter(|x| m.blocks.get(x).is_some_and(|s| s.last().is_some_and(|l| l.text != "unreachable"))).collect();
        let mut fresh: Vec<u32> = all.iter().copied().filter(|x| !seen.contains(x)).collect();
        fresh.sort_by_key(|x| (!ok.contains(x), first_line(m, *x)));
        next = match (fresh.split_first(), all.first()) {
            (Some((f, rest)), _) => {
                alt.extend(rest.iter().map(|r| (path.len(), *r)));
                Some(*f)
            }
            (None, Some(h)) => alt.iter().position(|&(p, x)| p >= start[h] && !seen.contains(&x)).map(|i| alt.remove(i).1),
            _ => None,
        };
    }
    path
}

fn inside(m: &Mir, reg: u32, (bb, i): (u32, u32)) -> bool {
    m.regions.get(&reg).is_some_and(|r| r.iter().any(|&(b, lo, hi)| b == bb && lo <= i && i <= hi))
}

fn moved_locals(rhs: &str) -> Vec<u32> {
    rhs.split("move ").skip(1).filter_map(mir::local).collect()
}

fn callee(rhs: &str) -> String {
    let (mut depth, mut out) = (0, String::new());
    for c in rhs.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '(' if depth == 0 => break,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.rsplit("::").find(|s| !s.is_empty()).unwrap_or("call").to_string()
}

fn events(m: &Mir) -> Vec<Ev> {
    let name = |n: u32| m.names.get(&n).filter(|x| user(&x.1) && !(x.0 == "iter" && m.types.get(&n).is_some_and(|t| t.contains("Iter")))).map(|x| x.0.clone());
    let path = walk(m);
    let stmts: Vec<_> = path.iter().map(|&(b, i)| &m.blocks[&b][i as usize]).collect();
    let mut last = 0;
    let lines: Vec<u32> = stmts.iter().map(|s| { if user(&s.file) && s.line > 0 { last = s.line } last }).collect();
    let (mut out, mut moved, mut alias, mut tmp, mut rel): (Vec<Ev>, HashSet<u32>, HashMap<u32, u32>, HashMap<u32, u32>, HashMap<usize, Vec<Ev>>) = Default::default();
    let mut live: HashSet<u32> = (1..=m.args).collect();
    for k in 1..=m.args {
        if let Some((n, _, l)) = m.names.get(&k).filter(|x| user(&x.1)) {
            out.push(("create", n.clone(), "parameter".into(), *l));
        }
    }
    let resolve = |n: u32, alias: &HashMap<u32, u32>| alias.get(&n).copied().or(name(n).map(|_| n));
    for (i, st) in stmts.iter().enumerate() {
        let line = lines[i];
        let t = st.text.as_str();
        let (dest, rhs) = match t.split_once(" = ") {
            Some((l, r)) if mir::local(l).is_some_and(|_| l[1..].chars().all(|c| c.is_ascii_digit())) => (mir::local(l), r),
            _ => (None, t),
        };
        let call = rhs.contains(" -> ");
        let main = rhs.split(" -> ").next().unwrap_or(rhs);
        let dn = dest.and_then(name);
        if let Some(x) = t.strip_prefix("drop(").and_then(mir::local) {
            if let Some(n) = name(x).filter(|_| !moved.contains(&x) && live.remove(&x)) {
                out.push(("drop", n, "".into(), line));
            }
        } else if let Some(r) = main.strip_prefix('&') {
            let r = r.trim_start_matches("two_phase ");
            let (kind, place) = r.strip_prefix("mut ").map_or(("&", r), |p| ("&mut", p));
            let base = mir::local(place).filter(|b| !m.types.get(b).is_some_and(|t| t.starts_with('&')));
            if let (Some(b), Some(n)) = (base, base.and_then(name)) {
                out.push(("borrow", n.clone(), kind.into(), line));
                let end = m.loans.get(&(path[i].0, path[i].1)).map_or(i, |&reg| (i..path.len()).rev().find(|&j| inside(m, reg, path[j])).unwrap_or(i));
                rel.entry(end).or_default().push(("release", n, kind.into(), lines[end]));
                if let Some(d) = dest.filter(|d| name(*d).is_none()) {
                    tmp.insert(d, b);
                }
            }
        } else {
            let srcs: Vec<u32> = moved_locals(main).into_iter().filter_map(|s| resolve(s, &alias)).collect();
            let temp = dest.filter(|d| *d != 0 && name(*d).is_none());
            if let (Some(d), Some(&s), None) = (temp, srcs.first(), call.then_some(())) {
                alias.insert(d, s);
            } else {
                let label = if dest == Some(0) { "return".to_string() } else if call { format!("{}()", callee(main)) } else { dn.clone().unwrap_or_default() };
                for s in srcs.iter().filter(|_| !label.is_empty()) {
                    let n = name(*s).unwrap_or_default();
                    out.push(if label == "drop()" { ("drop", n, String::new(), line) } else { ("move", n, label.clone(), line) });
                    moved.insert(*s);
                }
                if let (Some(n), Some(d)) = (dn, dest) {
                    moved.remove(&d);
                    live.insert(d);
                    if (call || srcs.is_empty()) && !m.types.get(&d).is_some_and(|t| t.starts_with('&')) {
                        let src = main.strip_prefix("copy ").and_then(mir::local).and_then(name);
                        let arg = if call { main.split("move ").nth(1).and_then(mir::local) } else { None };
                        let cl = arg.and_then(|a| tmp.get(&a)).and_then(|b| name(*b)).filter(|_| callee(main) == "clone");
                        let how = src.map(|s| format!("copy of {s}")).or(cl.map(|s| format!("clone of {s}"))).unwrap_or_default();
                        out.push(("create", n, how, line));
                    }
                }
            }
        }
        out.extend(rel.remove(&i).unwrap_or_default());
    }
    out
}

fn dedupe(v: Vec<Ev>) -> Vec<Ev> {
    let mut out: Vec<Ev> = vec![];
    for e in v {
        if out.last() != Some(&e) {
            out.push(e)
        }
    }
    out
}

fn collect(dump: &Path, root: &Path) -> Vec<Fun> {
    let mut files: Vec<PathBuf> = fs::read_dir(dump).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".nll.0.mir")).collect();
    files.sort();
    let mut fns = vec![];
    for p in files {
        let m = mir::parse(&fs::read_to_string(&p).unwrap_or_default());
        if m.name.contains("promoted") || m.name.contains("closure") || !m.blocks.contains_key(&0) {
            continue;
        }
        let ev = dedupe(events(&m));
        let at = m.names.values().filter(|x| user(&x.1)).min_by_key(|x| x.2);
        if let (false, Some((_, file, line))) = (ev.iter().all(|e| e.2 == "parameter"), at) {
            fns.push(Fun { name: pretty(&m.name, root), file: file.clone(), line: *line, events: ev });
        }
    }
    fns.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    fns
}

fn pretty(name: &str, root: &Path) -> String {
    let Some((pre, span, rest)) = name.split_once("<impl at ").and_then(|(p, n)| n.split_once(">::").map(|(a, b)| (p, a, b))) else { return name.to_string() };
    let mut p = span.split(':');
    let (file, line, c1) = (p.next().unwrap_or(""), p.next().and_then(mir::num).unwrap_or(1), p.next().and_then(mir::num).unwrap_or(1));
    let src = fs::read_to_string(root.join(file)).unwrap_or_default();
    let l = src.lines().nth(line as usize - 1).unwrap_or("");
    let t = l.get(c1 as usize - 1..).unwrap_or("").split('{').next().unwrap_or("").trim().trim_start_matches("impl").trim();
    format!("{pre}{}::{rest}", t.rsplit(" for ").next().unwrap_or(t).trim())
}

fn flags(dump: &Path) -> Vec<String> {
    ["-A", "warnings", "-Zdump-mir=nll", "-Zmir-include-spans=yes"].iter().map(|s| s.to_string()).chain([format!("-Zdump-mir-dir={}", dump.display())]).collect()
}

fn scrub(e: &[u8], dir: &Path) -> String {
    String::from_utf8_lossy(e).replace(&format!("{}/", dir.display()), "")
}

fn finish(dir: &Path, root: &Path, out: std::process::Output) -> Result<Report, String> {
    if !out.status.success() {
        return Err(scrub(&out.stderr, dir));
    }
    let fns = collect(&dir.join("dump"), root);
    let mut files: Vec<String> = fns.iter().map(|f| f.file.clone()).collect();
    files.sort();
    files.dedup();
    let files = files.into_iter().map(|f| (fs::read_to_string(root.join(&f)).unwrap_or_default(), f)).map(|(c, f)| (f, c)).collect();
    Ok(Report { fns, files })
}

fn tmp() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("ownview-an-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    fs::create_dir_all(dir.join("dump")).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn file(code: &str) -> Result<Report, String> {
    let dir = tmp()?;
    fs::write(dir.join("main.rs"), code).map_err(|e| e.to_string())?;
    let out = Command::new("rustc")
        .current_dir(&dir)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["--edition", "2021", "--crate-type", "lib", "--crate-name", "analyzed", "--emit=metadata", "--color", "never", "-o", "out.rmeta", "main.rs"])
        .args(flags(&dir.join("dump")))
        .output()
        .map_err(|e| e.to_string());
    let r = out.and_then(|o| finish(&dir, &dir, o));
    let _ = fs::remove_dir_all(&dir);
    r
}

pub fn project(root: &Path, extra: &[String]) -> Result<Report, String> {
    let dir = tmp()?;
    let out = Command::new("cargo")
        .current_dir(root)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["rustc", "--color", "never", "--target-dir"])
        .arg(dir.join("target"))
        .args(extra)
        .arg("--")
        .args(flags(&dir.join("dump")))
        .output()
        .map_err(|e| e.to_string());
    let r = out.and_then(|o| finish(&dir, root, o));
    let _ = fs::remove_dir_all(&dir);
    r
}

pub fn json(r: Result<Report, String>) -> String {
    match r {
        Err(e) => format!("{{\"ok\":false,\"stdout\":\"\",\"stderr\":{},\"events\":[],\"fns\":[],\"files\":{{}}}}", json::s(&e)),
        Ok(r) => {
            let fns: Vec<String> = r
                .fns
                .iter()
                .map(|f| {
                    let ev: Vec<String> = f.events.iter().map(|(k, a, b, l)| format!("[{},{},{},{l}]", json::s(k), json::s(a), json::s(b))).collect();
                    format!("{{\"name\":{},\"file\":{},\"line\":{},\"events\":[{}]}}", json::s(&f.name), json::s(&f.file), f.line, ev.join(","))
                })
                .collect();
            let files: Vec<String> = r.files.iter().map(|(n, c)| format!("{}:{}", json::s(n), json::s(c))).collect();
            format!("{{\"ok\":true,\"stdout\":\"\",\"stderr\":\"\",\"events\":[],\"fns\":[{}],\"files\":{{{}}}}}", fns.join(","), files.join(","))
        }
    }
}


#[cfg(test)]
mod tests {
    fn main_events(code: &str) -> Vec<(String, String, String, u32)> {
        let r = super::file(code).unwrap();
        r.fns.into_iter().find(|f| f.name == "main").unwrap().events.into_iter().map(|(k, a, b, l)| (k.to_string(), a, b, l)).collect()
    }

    #[test]
    fn borrow_ends_at_last_use() {
        let e = main_events("fn main() {\n    let mut s = String::from(\"a\");\n    let r = &s;\n    println!(\"{}\", r);\n    s.push('b');\n    let t = s;\n    drop(t);\n}\n");
        let at = |k: &str, a: &str, l: u32| e.iter().any(|x| x.0 == k && x.1 == a && x.3 == l);
        assert!(at("borrow", "s", 3) && at("release", "s", 4) && at("borrow", "s", 5) && at("release", "s", 5));
        assert!(e.contains(&("move".into(), "s".into(), "t".into(), 6)) && at("drop", "t", 7));
    }

    #[test]
    fn compile_error_is_reported() {
        assert!(super::file("fn main() { let s = String::new(); let t = s; let u = s; }").err().unwrap().contains("E0382"));
    }
}
