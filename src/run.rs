use crate::json;
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, OnceLock,
    },
    thread,
    time::Duration,
};

static N: AtomicUsize = AtomicUsize::new(0);
static RLIB: OnceLock<PathBuf> = OnceLock::new();
const LIB: &str = include_str!("lib.rs");

pub fn prepare() -> Result<(), String> {
    let ver = Command::new("rustc").arg("-vV").output().map_err(|e| format!("rustc not found on PATH ({e}). Install Rust from https://rustup.rs"))?;
    let mut h = DefaultHasher::new();
    (LIB, &ver.stdout).hash(&mut h);
    let dir = std::env::temp_dir().join(format!("ownview-{:016x}", h.finish()));
    let rlib = dir.join("libownview.rlib");
    if !rlib.exists() {
        let src = dir.join("lib.rs");
        fs::create_dir_all(&dir).and_then(|_| fs::write(&src, LIB)).map_err(|e| e.to_string())?;
        let out = Command::new("rustc")
            .args(["--edition", "2021", "--crate-type", "rlib", "--crate-name", "ownview", "--color", "never", "-o"])
            .arg(&rlib)
            .arg(&src)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into());
        }
    }
    RLIB.set(rlib).ok();
    Ok(())
}

pub struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    pub events: String,
}

impl Out {
    pub fn json(&self) -> String {
        format!("{{\"ok\":{},\"stdout\":{},\"stderr\":{},\"events\":{}}}", self.ok, json::s(&self.stdout), json::s(&self.stderr), self.events)
    }
}

fn reply(ok: bool, stdout: &str, stderr: &str, events: &str) -> Out {
    Out { ok, stdout: stdout.into(), stderr: stderr.into(), events: events.into() }
}

pub fn run(code: &str) -> Out {
    let dir = std::env::temp_dir().join(format!("ownview-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let (src, bin) = (dir.join("main.rs"), dir.join("main"));
    let rlib = RLIB.get().expect("prepare() not called");
    let out = fs::create_dir_all(&dir)
        .and_then(|_| fs::write(&src, code))
        .and_then(|_| {
            Command::new("rustc")
                .args(["--edition", "2021", "--color", "never", "--extern"])
                .arg(format!("ownview={}", rlib.display()))
                .arg("-o")
                .arg(&bin)
                .arg(&src)
                .output()
        });
    let res = match out {
        Err(e) => reply(false, "", &e.to_string(), "[]"),
        Ok(c) if !c.status.success() => reply(false, "", &String::from_utf8_lossy(&c.stderr), "[]"),
        Ok(_) => exec(&bin),
    };
    let _ = fs::remove_dir_all(&dir);
    let cache = format!("{}/", rlib.parent().unwrap().display());
    Out { stderr: res.stderr.replace(&format!("{}/", dir.display()), "").replace(&cache, "ownview/"), ..res }
}

fn exec(bin: &std::path::Path) -> Out {
    let child = match Command::new(bin).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return reply(false, "", &e.to_string(), "[]"),
    };
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || tx.send(child.wait_with_output()).ok());
    let out = match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(o)) => o,
        _ => {
            let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
            return reply(false, "", "timed out after 10s", "[]");
        }
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let events = text.lines().find_map(|l| l.strip_prefix("OWNVIEW:")).unwrap_or("[]");
    let stdout: Vec<_> = text.lines().filter(|l| !l.starts_with("OWNVIEW:")).collect();
    reply(out.status.success(), &stdout.join("\n"), &String::from_utf8_lossy(&out.stderr), events)
}
