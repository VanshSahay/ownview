use crate::json;
use std::{
    fs,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

static N: AtomicUsize = AtomicUsize::new(0);

fn reply(ok: bool, stdout: &str, stderr: &str, events: &str) -> String {
    format!(
        "{{\"ok\":{ok},\"stdout\":{},\"stderr\":{},\"events\":{events}}}",
        json::s(stdout),
        json::s(stderr)
    )
}

pub fn run(code: &str) -> String {
    let dir = std::env::temp_dir().join(format!("ownview-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let (src, bin) = (dir.join("main.rs"), dir.join("main"));
    let rlib = std::env::current_exe().unwrap().with_file_name("libownview.rlib");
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
    res
}

fn exec(bin: &std::path::Path) -> String {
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
