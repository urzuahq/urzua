//! Embeds the harness bundle (`bundle/`, `ADR-89`) into the binary.
//!
//! The table of adapters is generated from the directories under `bundle/`, so
//! it cannot lag the directory and the engine source never spells an adapter's
//! name: each directory is one adapter, named by its directory, holding
//! `adapter.json`, `settings.fragment.json` and, when it has one, `files/` (a tree installed at
//! the same relative paths).
//!
//! Also compiles in the release headings of the repository's `CHANGELOG.md`,
//! newest first, for the protected-paths judge's payload (`MILE-439`): read
//! offline, empty where the file is not beside the crate (a packaged crate).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn files_under(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|e| e.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files_under(&path, base, out);
        } else {
            out.push(path.strip_prefix(base).expect("under base").to_path_buf());
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let bundle = root.join("bundle");
    println!("cargo:rerun-if-changed=bundle");
    let mut adapters: Vec<PathBuf> = std::fs::read_dir(&bundle)
        .expect("bundle/ exists")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.is_dir())
        .collect();
    adapters.sort();
    let mut table = String::from("pub const ADAPTERS: &[Adapter] = &[\n");
    for dir in adapters {
        let name = dir
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .to_string();
        let mut files = Vec::new();
        if dir.join("files").is_dir() {
            files_under(&dir.join("files"), &dir.join("files"), &mut files);
        }
        let abs = |p: &Path| format!("{:?}", p.to_string_lossy());
        writeln!(table, "    Adapter {{\n        name: {name:?},").unwrap();
        writeln!(
            table,
            "        manifest: include_str!({}),",
            abs(&dir.join("adapter.json"))
        )
        .unwrap();
        writeln!(
            table,
            "        settings_fragment: include_str!({}),",
            abs(&dir.join("settings.fragment.json"))
        )
        .unwrap();
        table.push_str("        commands: &[\n");
        let mut commands = Vec::new();
        if dir.join("commands").is_dir() {
            files_under(&dir.join("commands"), &dir.join("commands"), &mut commands);
        }
        for f in commands {
            let rel = f.to_string_lossy().replace('\\', "/");
            writeln!(
                table,
                "            ({rel:?}, include_str!({})),",
                abs(&dir.join("commands").join(&f))
            )
            .unwrap();
        }
        table.push_str("        ],\n");
        table.push_str("        files: &[\n");
        for f in files {
            let rel = f.to_string_lossy().replace('\\', "/");
            writeln!(
                table,
                "            ({rel:?}, include_str!({})),",
                abs(&dir.join("files").join(&f))
            )
            .unwrap();
        }
        table.push_str("        ],\n    },\n");
    }
    table.push_str("];\n");
    let out =
        PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it")).join("bundle_table.rs");
    std::fs::write(out, table).expect("write the generated table");
    released_versions(&root);
}

/// `## <version> (<date>)` headings, in the file's order (newest first).
fn released_versions(root: &Path) {
    let changelog = root.join("../../../CHANGELOG.md");
    println!("cargo:rerun-if-changed={}", changelog.display());
    let text = std::fs::read_to_string(&changelog).unwrap_or_default();
    let versions: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("## ")?.split_whitespace().next())
        .filter(|v| v.split('.').count() == 3 && v.split('.').all(|p| p.parse::<u64>().is_ok()))
        .collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"))
        .join("released_versions.rs");
    std::fs::write(
        out,
        format!("pub(crate) const RELEASED_VERSIONS: &[&str] = &{versions:?};\n"),
    )
    .expect("write the release list");
}
