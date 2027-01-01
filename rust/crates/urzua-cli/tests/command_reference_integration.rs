//! Every command this build ships has a section in docs/reference/commands.md
//! with a usage line for it (`MILE-70`). The list is read from the `Commands:`
//! part of the binary's own `--help`, one level at a time.

mod common;

use std::path::Path;

/// The subcommands `urzua PATH --help` lists, without clap's own `help`.
fn subcommands(path: &[String]) -> Vec<String> {
    let out = common::urzua().args(path).arg("--help").output().unwrap();
    assert!(out.status.success(), "{path:?}: {out:?}");
    let help = String::from_utf8(out.stdout).unwrap();
    help.lines()
        .skip_while(|l| *l != "Commands:")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter(|l| l.starts_with("  ") && !l.starts_with("   "))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_string)
        .collect()
}

/// Every command that runs, as the words after `urzua`.
fn shipped(path: Vec<String>) -> Vec<Vec<String>> {
    let subs = subcommands(&path);
    if subs.is_empty() {
        return vec![path];
    }
    subs.into_iter()
        .flat_map(|sub| shipped([path.clone(), vec![sub]].concat()))
        .collect()
}

/// Whether a usage line documents `command`. A `<a | b>` in the line stands
/// for each of its words.
fn documents(usage: &str, command: &[String]) -> bool {
    let Some(mut rest) = usage.strip_prefix("urzua ") else {
        return false;
    };
    command.iter().all(|word| {
        rest = rest.trim_start();
        let (token, after) = match rest.strip_prefix('<').and_then(|r| r.split_once('>')) {
            Some(found) => found,
            None => rest.split_once(' ').unwrap_or((rest, "")),
        };
        rest = after;
        token.split('|').any(|t| t.trim() == word)
    })
}

/// The commands with no `## <name>` section in `page`, or none of whose
/// section's fenced usage lines names them.
fn undocumented(page: &str, commands: &[Vec<String>]) -> Vec<String> {
    let mut usage: Vec<(&str, &str)> = Vec::new();
    let (mut section, mut fenced) = ("", false);
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            usage.push((section, line));
        } else if let Some(title) = line.strip_prefix("## ") {
            section = title.trim();
        }
    }
    commands
        .iter()
        .filter(|c| !usage.iter().any(|(s, l)| *s == c[0] && documents(l, c)))
        .map(|c| c.join(" "))
        .collect()
}

fn page() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/commands.md");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn every_shipped_command_has_a_section_in_the_command_reference() {
    let commands = shipped(Vec::new());
    assert!(
        commands.contains(&vec!["check".to_string()])
            && commands.contains(&["harness", "run", "edit"].map(String::from).to_vec()),
        "the help was not read: {commands:?}"
    );
    let missing = undocumented(&page(), &commands);
    assert!(
        missing.is_empty(),
        "docs/reference/commands.md has no section with a usage line for: {missing:?}"
    );
}

#[test]
fn a_removed_section_and_a_removed_usage_line_are_each_named() {
    let commands = shipped(Vec::new());
    let page = page();
    let start = page.find("\n## graph\n").unwrap();
    let end = start + 1 + page[start + 1..].find("\n## ").unwrap();
    let without_section = format!("{}{}", &page[..start], &page[end..]);
    assert_eq!(undocumented(&without_section, &commands), ["graph"]);

    let without_line = page.replace("urzua hooks status\n", "");
    assert_eq!(undocumented(&without_line, &commands), ["hooks status"]);
}
