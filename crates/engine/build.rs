// SPDX-License-Identifier: AGPL-3.0-only
//! Pre-compiles the bundled rules and embeds the offline OSV snapshot, so the
//! CLI works offline and ships as a single file.
//!
//! Every `rules/*.yaml` is parsed with the engine's own rule types
//! (`src/rule_spec.rs`) and validated here: a rule with a typo, a missing
//! translation or a regex that does not compile fails the build. The engine
//! then reads the validated rules as compact JSON, so YAML is never parsed
//! at run time and `serde_yaml` stays out of the binary.
//!
//! The generated code only names files relative to `CARGO_MANIFEST_DIR` and
//! `OUT_DIR`, never an absolute path of the machine that built it.

#![allow(dead_code)]

use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

#[path = "src/i18n.rs"]
mod i18n;
#[path = "src/model.rs"]
mod model;
#[path = "src/rule_spec.rs"]
mod rule_spec;

fn files(dir: &str, ext: &str) -> Vec<std::path::PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {dir}: {e}"))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    entries.sort();
    println!("cargo:rerun-if-changed={dir}");
    entries
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_else(|| panic!("{} has a name that is not UTF-8", p.display()))
        .to_string()
}

fn main() {
    for f in ["src/i18n.rs", "src/model.rs", "src/rule_spec.rs"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let out = Path::new(&out_dir);

    let mut rules = Vec::new();
    let mut errors = Vec::new();
    for p in files("rules", "yaml") {
        let file = name_of(&p);
        let src = fs::read_to_string(&p).unwrap_or_else(|e| panic!("reading {file}: {e}"));
        match serde_yaml::from_str::<rule_spec::Rule>(&src) {
            Ok(rule) => match rule.validate() {
                Ok(()) => rules.push(rule),
                Err(e) => errors.push(format!("{file}: {e}")),
            },
            Err(e) => errors.push(format!("{file}: {e}")),
        }
    }
    let rules = match rule_spec::sorted_unique(rules) {
        Ok(r) => r,
        Err(e) => {
            errors.push(e);
            Vec::new()
        }
    };
    if !errors.is_empty() {
        panic!("invalid bundled rules:\n  {}", errors.join("\n  "));
    }
    let json = serde_json::to_string(&rules).expect("rules serialize");
    let digest = Sha256::digest(json.as_bytes());
    let digest: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    fs::write(out.join("rules.json"), &json).expect("writing rules.json");

    let mut code = String::new();
    code.push_str("pub static RULES_JSON: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/rules.json\"));\n");
    code.push_str(&format!("pub const RULES_DIGEST: &str = {digest:?};\n"));
    code.push_str("pub static OSV_FILES: &[(&str, &str)] = &[\n");
    for p in files("data/osv", "json") {
        let file = name_of(&p);
        code.push_str(&format!(
            "    ({file:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/osv/\", {file:?}))),\n"
        ));
    }
    code.push_str("];\n");
    // The top-packages snapshot (src/osvdb.rs), refreshed from the osv-db workflow.
    println!("cargo:rerun-if-changed=data/osv/top.lpdb");
    code.push_str("pub static OSV_TOP: &[u8] = include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/osv/top.lpdb\"));\n");
    fs::write(out.join("embedded.rs"), code).expect("writing embedded.rs");
}
