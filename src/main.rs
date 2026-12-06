mod json;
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
    let port: u16 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(7777);
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| {
        eprintln!("could not listen on 127.0.0.1:{port}: {e}\ntry another port: ownview {}", port + 1);
        exit(1)
    });
    let mut b = [0u8; 16];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("urandom");
    let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    println!("{url}");
    if !args.iter().any(|a| a == "--no-open") {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = Command::new(opener).arg(&url).spawn();
    }
    server::serve(listener, token);
}
