mod analyze;
mod json;
mod mir;
mod labs;
mod run;
mod server;
mod site;

use std::{fs::File, io::Read, net::TcpListener, process::{exit, Command}};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run::prepare() {
        eprintln!("{e}");
        exit(1);
    }
    if args.first().is_some_and(|a| a == "export") {
        return site::export(args.get(1).map_or("site", String::as_str));
    }
    let analyzing = args.first().is_some_and(|a| a == "analyze");
    if analyzing {
        let p = std::path::Path::new(args.get(1).filter(|a| !a.starts_with("--")).map_or(".", String::as_str));
        let extra: Vec<String> = args.iter().skip(2).filter(|a| !matches!(a.as_str(), "--no-open" | "--json") && a.parse::<u16>().is_err()).cloned().collect();
        let r = if p.is_dir() { analyze::project(p, &extra) } else { std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|c| analyze::file(&c)) };
        let j = analyze::json(r);
        if args.iter().any(|a| a == "--json") {
            return println!("{j}");
        }
        analyze::PRELOAD.set(j).ok();
    }
    let port: u16 = args.iter().skip(analyzing as usize).find_map(|a| a.parse().ok()).unwrap_or(7777);
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| {
        eprintln!("could not listen on 127.0.0.1:{port}: {e}\ntry another port: ownview {}", port + 1);
        exit(1)
    });
    let mut b = [0u8; 16];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("urandom");
    let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let url = if analyzing { format!("http://127.0.0.1:{port}/lab?t={token}#/analyze") } else { format!("http://127.0.0.1:{port}/?t={token}") };
    println!("{url}");
    if !args.iter().any(|a| a == "--no-open") {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = Command::new(opener).arg(&url).spawn();
    }
    server::serve(listener, token);
}
