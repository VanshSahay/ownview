mod json;
mod labs;
mod run;
mod server;

use std::{fs::File, io::Read};

fn main() {
    let port = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(7777);
    let mut b = [0u8; 16];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("urandom");
    let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
    println!("http://127.0.0.1:{port}/?t={token}");
    server::serve(port, token).unwrap();
}
