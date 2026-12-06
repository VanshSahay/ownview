use crate::{analyze, labs, run};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
};

pub fn serve(listener: TcpListener, token: String) {
    let token = Arc::new(token);
    for s in listener.incoming().flatten() {
        let t = token.clone();
        thread::spawn(move || handle(s, &t));
    }
}

fn handle(mut s: TcpStream, token: &str) {
    let _ = respond(&mut s, token);
}

fn respond(s: &mut TcpStream, token: &str) -> io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("").to_string();
    let (mut len, mut authed) = (0usize, false);
    loop {
        line.clear();
        r.read_line(&mut line)?;
        let Some((k, v)) = line.split_once(':') else { break };
        match k.to_ascii_lowercase().as_str() {
            "content-length" => len = v.trim().parse().unwrap_or(0).min(1 << 20),
            "x-token" => authed = v.trim() == token,
            _ => {}
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    let (status, ct, out) = match (method.as_str(), path.as_str()) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", include_str!("../web/landing.html").into()),
        ("GET", "/docs") => ("200 OK", "text/html; charset=utf-8", include_str!("../web/docs.html").into()),
        ("GET", "/lab") => ("200 OK", "text/html; charset=utf-8", include_str!("../web/lab.html").into()),
        ("GET", "/api/labs") if authed => ("200 OK", "application/json; charset=utf-8", labs::all().into()),
        ("POST", "/api/run") if authed => ("200 OK", "application/json; charset=utf-8", run::run(&String::from_utf8_lossy(&body)).json().into()),
        ("POST", "/api/analyze") if authed => ("200 OK", "application/json; charset=utf-8", analyze::json(analyze::file(&String::from_utf8_lossy(&body))).into()),
        ("GET", "/api/preload") if authed => ("200 OK", "application/json; charset=utf-8", analyze::PRELOAD.get().map_or("null", String::as_str).into()),
        ("GET", "/fonts/geist-pixel.woff2") => ("200 OK", "font/woff2", include_bytes!("../web/fonts/geist-pixel.woff2").to_vec()),
        (_, "/api/labs" | "/api/run" | "/api/analyze" | "/api/preload") => ("403 Forbidden", "text/plain; charset=utf-8", "bad token".into()),
        _ => ("404 Not Found", "text/plain; charset=utf-8", "not found".into()),
    };
    write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len())?;
    s.write_all(&out)
}
