use crate::{labs, run};
use std::{fs, path::Path, process::exit};

fn page(s: &str) -> String {
    s.replace("href=\"/lab", "href=\"lab.html")
        .replace("href=\"/docs\"", "href=\"docs.html\"")
        .replace("href=\"/\"", "href=\"index.html\"")
        .replace("url(/fonts/", "url(fonts/")
}

pub fn export(dir: &str) {
    let d = Path::new(dir);
    fs::create_dir_all(d.join("fonts")).unwrap();
    let (mut items, mut bad) = (vec![], 0);
    for l in labs::list() {
        let r = run::run(&l.code);
        let code = l.title.split(['(', ')']).nth(1).filter(|c| c.starts_with('E'));
        let want_err = l.cat == "Compiler errors";
        let good = if want_err { !r.ok && code.is_none_or(|c| r.stderr.contains(&format!("error[{c}]"))) } else { r.ok && r.events != "[]" };
        if !good {
            bad += 1;
            eprintln!("FAIL {}: ok={} events={}\n{}", l.id, r.ok, r.events.len(), r.stderr);
        }
        items.push(l.json(Some(&r.json())));
    }
    if bad > 0 {
        eprintln!("{bad} lab(s) failed");
        exit(1);
    }
    fs::write(d.join("labs.json"), format!("[{}]", items.join(","))).unwrap();
    fs::write(d.join("index.html"), page(include_str!("../web/landing.html"))).unwrap();
    fs::write(d.join("lab.html"), page(include_str!("../web/lab.html"))).unwrap();
    fs::write(d.join("docs.html"), page(include_str!("../web/docs.html"))).unwrap();
    fs::write(d.join("fonts/geist-pixel.woff2"), include_bytes!("../web/fonts/geist-pixel.woff2")).unwrap();
    fs::write(d.join("fonts/LICENSE-Geist.txt"), include_str!("../web/fonts/LICENSE-Geist.txt")).unwrap();
    fs::write(d.join(".nojekyll"), "").unwrap();
    println!("checked {} labs, wrote {dir}", items.len());
}
