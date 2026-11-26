// SPDX-License-Identifier: AGPL-3.0-only
//! Embeds every `rules/*.yaml` and `data/osv/*.json` file into the engine binary,
//! so the CLI works offline and ships as a single file.

use std::{env, fs, path::Path};

fn embed(dir: &str, ext: &str, out: &mut String, name: &str) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {dir}: {e}"))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    entries.sort();
    out.push_str(&format!("pub static {name}: &[(&str, &str)] = &[\n"));
    for p in entries {
        let abs = fs::canonicalize(&p).unwrap();
        let file = p.file_name().unwrap().to_string_lossy().to_string();
        out.push_str(&format!(
            "    ({file:?}, include_str!({:?})),\n",
            abs.to_string_lossy()
        ));
    }
    out.push_str("];\n");
    println!("cargo:rerun-if-changed={dir}");
}

fn main() {
    let mut out = String::new();
    embed("rules", "yaml", &mut out, "RULE_FILES");
    embed("data/osv", "json", &mut out, "OSV_FILES");
    let dest = Path::new(&env::var("OUT_DIR").unwrap()).join("embedded.rs");
    fs::write(dest, out).unwrap();
}
