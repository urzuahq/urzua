//! What urzua writes besides records: a page to the place a caller names or to
//! urzua's own folder, and the lock, caches and snapshots it keeps there. A page
//! meets the path gates like any other file, urzua's own files are never written
//! through a link, and nothing is written inside a git directory.
//!
//! Verifies: SPEC-8
#![cfg(unix)]

mod common;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const CONFIG: &str = ".urzua/config.yaml";
const ONE: &str = "docs/adr/ADR-1-a.md";
const PAGES: &[&[&str]] = &[&["board"], &["roadmap", "--format", "html"]];
const SETTINGS: &str = "schema_version: 2
rules: {embodiment.consistency: error}
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Embodiment, Realized-by]
";

fn repo(gate: &[&str]) -> common::TempDir {
    let dir = common::TempDir::new("urzua-own-files");
    fill(&dir, gate);
    dir
}

fn fill(dir: &Path, gate: &[&str]) {
    for d in ["docs/adr", ".urzua", "shared", "src"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("shared/kept.txt"), "kept\n").unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join(CONFIG), SETTINGS).unwrap();
    std::fs::write(
        dir.join(ONE),
        "---\nStatus: Accepted\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n---\n# ADR-1: a\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n",
    )
    .unwrap();
    if !gate.is_empty() {
        common::gate_paths(dir, gate);
    }
    commit(dir);
}

fn commit(dir: &Path) {
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "t@example.com"],
        &["config", "user.name", "t"],
        &["add", "-A"],
        &["commit", "-q", "-m", "fixture"],
    ] {
        common::git(dir, args);
    }
}

fn run(dir: &Path, args: &[&str], more: &[&str]) -> (i32, String) {
    let out = common::urzua()
        .args(args)
        .args(more)
        .current_dir(dir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code().unwrap(), text)
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn names(dir: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir).unwrap();
    all.map(|e| e.unwrap().path()).collect()
}

#[test]
fn a_page_meets_the_path_gates_on_the_file_it_is_written_to() {
    for page in PAGES {
        for (gate, want) in [("shared", 2), ("elsewhere", 0)] {
            let dir = repo(&[gate]);
            let kept = dir.join("shared/kept.txt");
            symlink("shared/kept.txt", dir.join("link.html")).unwrap();
            symlink("shared", dir.join("folder")).unwrap();
            for out in ["shared/kept.txt", "link.html", "folder/kept.txt"] {
                std::fs::write(&kept, "kept\n").unwrap();
                let (code, said) = run(&dir, page, &["--out", out]);
                assert_eq!(code, want, "{page:?} {out}: {said}");
                assert_eq!(said.contains("path gate"), want == 2, "{out}: {said}");
                assert_eq!(text(&kept) == "kept\n", want == 2, "{page:?} {out}");
            }
            std::fs::write(dir.join("loose.yaml"), SETTINGS).unwrap();
            let (code, said) = run(
                &dir,
                &["--config", "loose.yaml"],
                &[page, &["--out", "shared/kept.txt"][..]].concat(),
            );
            assert_eq!(code, want, "{page:?} under another configuration: {said}");
            let (code, said) = run(&dir, page, &["--out", "shared/more/p.html"]);
            assert_eq!(code, want, "{said}");
            assert_eq!(dir.join("shared/more").exists(), want == 0);
        }
    }
}

#[test]
fn a_page_leaves_the_repository_only_to_the_callers_own_file() {
    for page in PAGES {
        let outside = common::TempDir::new("urzua-own-files-out");
        let dir = repo(&["shared"]);
        let theirs = outside.join("theirs.html");
        std::fs::write(&theirs, "theirs\n").unwrap();
        symlink(&theirs, dir.join("link.html")).unwrap();
        let (code, said) = run(&dir, page, &["--out", "link.html"]);
        assert_eq!(code, 2, "{page:?}: {said}");
        assert_eq!(text(&theirs), "theirs\n");

        let (code, said) = run(&dir, page, &["--out", theirs.to_str().unwrap()]);
        assert_eq!(code, 0, "{page:?}: {said}");
        assert!(text(&theirs).contains("<html"), "{page:?}");
        let (code, said) = run(&dir, page, &["--out", "/dev/null"]);
        assert_eq!(code, 0, "{page:?}: {said}");
        assert!(!Path::new("/dev/null").is_file());
    }
}

#[test]
fn a_page_replaces_the_file_and_leaves_its_hard_linked_twin() {
    for page in PAGES {
        let dir = repo(&["shared"]);
        std::fs::hard_link(dir.join("shared/kept.txt"), dir.join("p.html")).unwrap();
        let (code, said) = run(&dir, page, &["--out", "p.html"]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(text(&dir.join("shared/kept.txt")), "kept\n", "{page:?}");
    }
}

#[test]
fn a_roadmap_of_several_repositories_meets_the_gates_of_each() {
    for (gate, want) in [("shared", 2), ("elsewhere", 0)] {
        let both = common::TempDir::new("urzua-own-files-two");
        let (here, other) = (both.join("here"), both.join("other"));
        fill(&here, &[]);
        fill(&other, &[gate]);
        let more = ["--repo", "../other", "--out", "../other/shared/kept.txt"];
        let (code, said) = run(&here, PAGES[1], &more);
        assert_eq!(code, want, "{said}");
        assert_eq!(text(&other.join("shared/kept.txt")) == "kept\n", want == 2);
    }
}

#[test]
fn a_page_of_urzuas_own_folder_is_never_written_through_a_link() {
    for page in PAGES {
        let name = format!("{}.html", page[0]);
        for inside in [true, false] {
            let outside = common::TempDir::new("urzua-own-files-out");
            for folder in [true, false] {
                let dir = repo(&[]);
                let to = match inside {
                    true => dir.join("shared"),
                    false => outside.to_path_buf(),
                };
                let real = to.join(&name);
                std::fs::write(&real, "kept\n").unwrap();
                if folder {
                    symlink(&to, dir.join(".urzua/cache")).unwrap();
                } else {
                    std::fs::create_dir(dir.join(".urzua/cache")).unwrap();
                    symlink(&real, dir.join(".urzua/cache").join(&name)).unwrap();
                }
                let (code, said) = run(&dir, page, &[]);
                assert_eq!(code, 2, "{page:?} {inside} {folder}: {said}");
                assert_eq!(text(&real), "kept\n", "{page:?} {inside} {folder}");
            }
        }
        let dir = repo(&["elsewhere"]);
        let (code, said) = run(&dir, page, &[]);
        assert_eq!(code, 0, "{said}");
        assert!(text(&dir.join(".urzua/cache").join(name)).contains("<html"));
    }
}

const FIX: &[&str] = &[
    "fix", "--apply", "--ids", ONE, "--by", "t", "--actor", "agent",
];

#[test]
fn the_lock_and_the_drafting_snapshot_are_never_written_through_a_link() {
    for inside in [true, false] {
        let outside = common::TempDir::new("urzua-own-files-out");
        let dir = repo(&[]);
        let to = match inside {
            true => dir.join("shared"),
            false => outside.to_path_buf(),
        };
        symlink(&to, dir.join(".urzua/cache")).unwrap();
        let before = (names(&to), text(&dir.join(ONE)));
        let (code, said) = run(&dir, FIX, &[]);
        assert_eq!(code, 2, "{said}");
        assert!(said.contains("is a symbolic link"), "{said}");
        let (_, said) = run(&dir, &["harness", "record", "new", "adr", "T"], &[]);
        assert!(said.contains("is a symbolic link"), "{said}");
        assert_eq!((names(&to), text(&dir.join(ONE))), before);
    }

    // The whole `.urzua` folder may live elsewhere in the repository.
    let dir = repo(&[]);
    std::fs::rename(dir.join(".urzua"), dir.join("shared/conf")).unwrap();
    symlink("shared/conf", dir.join(".urzua")).unwrap();
    let (code, said) = run(&dir, FIX, &[]);
    assert_eq!(code, 0, "{said}");
}

/// The ways a path in the repository can be in a git directory.
#[test]
fn nothing_is_written_inside_a_git_directory() {
    let dir = repo(&[]);
    let apart = dir.join("apart");
    common::git(
        &dir,
        &["init", "-q", "--separate-git-dir", "apart", "nested"],
    );
    common::git(&dir, &["init", "-q", "--bare", "store"]);
    common::git(&dir, &["worktree", "add", "-q", "tree"]);
    symlink(".git/hooks", dir.join("hooks")).unwrap();
    let before = text(&dir.join("nested/.git"));
    for out in [
        ".git/hooks/post-commit",
        ".GIT/hooks/post-commit",
        "hooks/post-commit",
        "nested/.git",
        "tree/.git",
        "apart/hooks/post-commit",
        "store/hooks/post-commit",
    ] {
        for page in PAGES {
            let (code, said) = run(&dir, page, &["--out", out]);
            assert_eq!(code, 2, "{page:?} {out}: {said}");
            assert!(said.contains("git directory"), "{out}: {said}");
        }
        let (code, said) = run(&dir, &["--config", out, "init", "--types", "rfc"], &[]);
        assert_eq!(code, 2, "{out}: {said}");
    }
    assert!(!apart.join("hooks/post-commit").exists());
    assert!(!dir.join(".git/hooks/post-commit").exists());
    assert_eq!(text(&dir.join("nested/.git")), before);

    // From a linked worktree, whose own git directory is another repository path.
    let tree = dir.join("tree");
    let (code, said) = run(&tree, PAGES[0], &["--out", "../.git/hooks/post-commit"]);
    assert_eq!(code, 2, "{said}");
    let (code, said) = run(&tree, FIX, &[]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn a_worktree_kept_inside_the_git_directory_is_written_as_any_other() {
    let dir = repo(&[]);
    common::git(&dir, &["worktree", "add", "-q", ".git/trees/one"]);
    let tree = dir.join(".git/trees/one");
    for (args, more) in [(FIX, &[][..]), (PAGES[0], &["--out", "p.html"])] {
        let (code, said) = run(&tree, args, more);
        assert_eq!(code, 0, "{args:?}: {said}");
    }
    let (code, said) = run(&tree, PAGES[0], &["--out", "../../hooks/post-commit"]);
    assert_eq!(code, 2, "{said}");
}
