use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=labs");
    let mut files: Vec<_> = fs::read_dir("labs").unwrap().flatten().map(|e| e.path()).collect();
    files.sort();
    let items: String = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "lab"))
        .map(|p| format!("({:?}, include_str!({:?})),\n", p.file_stem().unwrap().to_string_lossy(), fs::canonicalize(p).unwrap().to_string_lossy()))
        .collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("labs.rs"), format!("pub const EMBEDDED: &[(&str, &str)] = &[\n{items}];")).unwrap();
}
