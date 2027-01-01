//! Shared, non-command-specific plumbing every command builds on: locating
//! the repo root, loading config, loading records, and scoping/annotating
//! what was discovered. None of this is a command in its own right.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use urzua_core::config::{Config, LocatorKind};
use urzua_core::record::Record;
use urzua_core::report::{Failure, Notice, NoticeSeverity, ScopeSource};
use urzua_core::rules;

/// The contract value for how a run selected its records. The adapter lives
/// here because `urzua-core` (which owns `ScopeSource`) and `urzua-io` (which
/// owns `DiscoverySource`) cannot see each other -- `urzua-cli` is the only
/// crate that does. One function, not one per command, so the two can never
/// disagree about the same fact (ADR-0030).
pub(crate) fn scope_source(source: urzua_io::DiscoverySource) -> ScopeSource {
    match source {
        urzua_io::DiscoverySource::GitTracked => ScopeSource::TrackedSweep,
        urzua_io::DiscoverySource::Argv => ScopeSource::Argv,
        urzua_io::DiscoverySource::GitDiff => ScopeSource::GitDiff,
    }
}

/// There is no fallback that walks the directory (`BUG-170`, SPEC-2): discovery
/// is the tracked set, so a command that reads a repository needs one.
pub(crate) fn find_repo_root(paths: &[PathBuf]) -> Result<PathBuf, String> {
    let start = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
    let mut dir = start
        .canonicalize()
        .map_err(|e| format!("could not resolve {}: {e}", start.display()))?;
    if dir.is_file() {
        dir = dir
            .parent()
            .ok_or_else(|| "path has no parent directory".to_string())?
            .to_path_buf();
    }
    loop {
        if dir.join(".git").exists() {
            return Ok(dir);
        }
        match dir.parent() {
            Some(parent) => dir = parent.to_path_buf(),
            None => return Err(NO_GIT_REPOSITORY.to_string()),
        }
    }
}

/// No `next_action`: the remedy is running from the right directory, which only
/// the caller knows, or making this one a repository, which may be wrong.
const NO_GIT_REPOSITORY: &str = "urzua needs a git repository: no .git directory found above the given path; run urzua from inside the repository's working tree, with any path argument inside it (`git init` makes a directory a repository)";

/// One place that names the config file, so a format change is one edit
/// rather than fourteen (ADR-52).
pub(crate) fn default_config_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".urzua/config.yaml")
}

pub(crate) fn load_config(path: &PathBuf) -> Result<Config, Failure> {
    let content = std::fs::read_to_string(path).map_err(|e| {
        Failure::of(
            urzua_core::report::FailureKind::Config,
            format!("could not read config at {}: {e}", path.display()),
        )
    })?;
    let config = urzua_core::config::parse(&content).map_err(|e| match e {
        // The structured form rides along so a could-not-run report can carry
        // `{found, supported, current, migration}` (`ADR-77`).
        urzua_core::config::ConfigError::SchemaVersionOutOfWindow(v) => Failure {
            message: v.to_string(),
            kind: urzua_core::report::FailureKind::Config,
            schema_version: Some(Box::new(v)),
            next: None,
        },
        other => Failure::of(
            urzua_core::report::FailureKind::Config,
            crate::commands::gate_statuses::with_statuses_in_use(&content, other.to_string()),
        ),
    })?;
    urzua_core::rules::set_name_id_prefixes(&config);
    Ok(config)
}

/// Whether a record type governs the file at `rel_path`
/// ([`urzua_core::config::RecordTypeConfig::governs_path`]). The one predicate
/// `load_records` and the post-command check share.
pub(crate) fn type_governs(
    type_config: &urzua_core::config::RecordTypeConfig,
    rel_path: &Path,
) -> bool {
    type_config.governs_path(rel_path)
}

/// Whether any record type of `config` governs the file at `rel_path`.
pub(crate) fn is_governed(config: &Config, rel_path: &Path) -> bool {
    config
        .record_types
        .values()
        .any(|t| type_governs(t, rel_path))
}

/// The regular files in the record directory `dir` (repository-relative), as
/// repository-relative paths, and with `recursive` those in every folder
/// beneath it (`MILE-254`). A symlinked folder is not entered, so a link
/// cannot loop the walk or lead it out of the repository.
pub(crate) fn files_in_record_dir(
    repo_root: &Path,
    dir: &str,
    recursive: bool,
) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut pending = vec![PathBuf::from(dir)];
    let mut first = true;
    while let Some(rel_dir) = pending.pop() {
        let entries = match std::fs::read_dir(repo_root.join(&rel_dir)) {
            Ok(entries) => entries,
            Err(e) if first => return Err(e),
            Err(_) => continue,
        };
        first = false;
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let rel = rel_dir.join(entry.file_name());
            if kind.is_file() {
                out.push(rel);
            } else if recursive && kind.is_dir() {
                pending.push(rel);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Every directory some record type declares, sorted, once each.
fn record_dirs(config: &Config) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = config
        .record_types
        .values()
        .flat_map(|t| t.all_dirs().map(PathBuf::from))
        .collect();
    dirs.sort();
    dirs.dedup();
    dirs
}

/// The files a run reads (`ADR-92`): the tracked and staged files, plus, when
/// the configuration sets `discovery.include_untracked`, the untracked,
/// non-ignored record files directly under a declared record directory. The one
/// call every command makes, so `check`, `file_texts` and `session` cannot see
/// different corpora.
pub(crate) fn discover_files(
    repo_root: &Path,
    config: &Config,
) -> Result<urzua_io::DiscoveredFiles, urzua_io::DiscoveryError> {
    if !config.discovery.include_untracked {
        return urzua_io::discover_tracked_files(repo_root, None);
    }
    let dirs = record_dirs(config);
    let governs = |p: &Path| is_governed(config, p);
    urzua_io::discover_tracked_files(
        repo_root,
        Some(&urzua_io::UntrackedInclusion {
            dirs: &dirs,
            governs: &governs,
        }),
    )
}

/// The untracked, non-ignored files under a declared record directory that a
/// record type governs: what the option would include (`ADR-92` clause 2),
/// listed so a run that did not include them can name them (clause 4).
pub(crate) fn untracked_record_files(
    repo_root: &Path,
    config: &Config,
) -> Result<Vec<PathBuf>, urzua_io::DiscoveryError> {
    let dirs = record_dirs(config);
    let governs = |p: &Path| is_governed(config, p);
    urzua_io::untracked_governed_files(
        repo_root,
        &urzua_io::UntrackedInclusion {
            dirs: &dirs,
            governs: &governs,
        },
    )
}

/// The resolved document model a record type declares, or the empty model when
/// it declares none.
pub(crate) fn resolved_model(
    type_name: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
) -> Result<urzua_core::document_model::RecordModel, String> {
    urzua_core::document_model::record_model(type_name, type_config)
}

/// The tracked record files that are not a regular file at their own path:
/// a symlink, a file behind a symlinked directory, or an entry git records as a
/// symlink that this checkout wrote as a plain file (`core.symlinks` false);
/// and every declared record directory, or directory above one, that is itself
/// a symlink (`ADR-89` amendment of 2026-11-14, `MILE-236`). The shared guard:
/// a record must be read where it is tracked, whatever command is reading,
/// because a link lets the content a gate judges live at a path no gate names
/// (a link to a file outside the repository, to a file no record type governs,
/// or to a sibling that is not itself a record). Aliases have no use a record
/// needs, so none is allowed. A path that does not resolve (a removed or
/// dangling record) or resolves to a directory is left to the loader's own
/// errors.
pub(crate) fn escaping_records(
    repo_root: &Path,
    paths: &[PathBuf],
    index_symlinks: &HashSet<PathBuf>,
    config: &Config,
) -> Vec<urzua_core::rules::EscapingRecord> {
    let Ok(root) = repo_root.canonicalize() else {
        return Vec::new();
    };
    let shown = |real: &Path| {
        real.strip_prefix(&root)
            .map_or_else(|_| real.display().to_string(), |r| r.display().to_string())
    };
    let mut out = linked_record_dirs(&root, index_symlinks, config, &shown);
    for rel in paths {
        if !is_governed(config, rel) {
            continue;
        }
        let on_disk_link = is_link(&repo_root.join(rel));
        if index_symlinks.contains(rel) && !on_disk_link {
            out.push(urzua_core::rules::EscapingRecord {
                path: rel.clone(),
                reason: "that git records as a symbolic link (mode 120000), but is a plain file here holding the link's target (core.symlinks is false, or the link was replaced by a file not yet staged) (a record is read where it is tracked, never through a link)".to_string(),
            });
            continue;
        }
        let Ok(real) = repo_root.join(rel).canonicalize() else {
            continue;
        };
        if real.is_dir() || real == root.join(rel) {
            continue;
        }
        out.push(urzua_core::rules::EscapingRecord {
            path: rel.clone(),
            reason: format!(
                "that points to {} instead of being a regular file at its own path (a record is read where it is tracked, never through a link)",
                shown(&real)
            ),
        });
    }
    out.extend(linked_folders_beneath(
        repo_root,
        index_symlinks,
        config,
        &shown,
    ));
    out
}

/// Each tracked link that sits where a record folder could be, beneath a
/// directory of a type that walks beneath its directories (`recursive`, or
/// `layout: folder`): git tracks the link and none of the records behind it,
/// and the link's own path is no record's path, so without this they would
/// leave the corpus with nothing reported. A link to a file there is refused
/// too, so no link can sit where a folder of records is read.
fn linked_folders_beneath(
    repo_root: &Path,
    index_symlinks: &HashSet<PathBuf>,
    config: &Config,
    shown: &dyn Fn(&Path) -> String,
) -> Vec<urzua_core::rules::EscapingRecord> {
    let mut found: Vec<&PathBuf> = index_symlinks
        .iter()
        .filter(|rel| {
            !is_governed(config, rel)
                && config
                    .record_types
                    .values()
                    .any(|t| t.walks_beneath() && t.owns_dir(rel.parent()))
                && std::fs::symlink_metadata(repo_root.join(rel)).is_ok()
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|rel| {
            let link = link_target(repo_root, rel, shown);
            let reason = if link.folder {
                format!(
                    "to {}{}, and it sits where records are read beneath a record directory: every record behind it is read through the link or not at all, where no gate on {} looks (a record is read where it is tracked, never through a link)",
                    link.shown,
                    link.held_as_file,
                    rel.display()
                )
            } else {
                format!(
                    "to {}{}{}, and it sits beneath a record directory whose type reads the folders under it (`recursive` or `layout: folder`): a link there is refused whatever it points to, because one pointing to a folder would carry records past every gate on {} (a record is read where it is tracked, never through a link)",
                    link.shown,
                    if link.file { ", a file" } else { "" },
                    link.held_as_file,
                    rel.display()
                )
            };
            urzua_core::rules::EscapingRecord {
                path: rel.clone(),
                reason,
            }
        })
        .collect()
}

/// Where a tracked link points, as a finding names it.
struct LinkTarget {
    /// Repository-relative where it resolves inside, else the path as resolved.
    shown: String,
    folder: bool,
    file: bool,
    /// Empty, or the note that this checkout holds the link as a plain file.
    held_as_file: &'static str,
}

/// Where the link at `rel` points: read from the link itself, or, where this
/// checkout holds a plain file in its place, from the link text git's index
/// records (so the finding never names the plain file as its own target).
fn link_target(repo_root: &Path, rel: &Path, shown: &dyn Fn(&Path) -> String) -> LinkTarget {
    let unresolved = |text: String| LinkTarget {
        shown: text,
        folder: false,
        file: false,
        held_as_file: "",
    };
    let at = repo_root.join(rel);
    let (resolved, held_as_file) = if is_link(&at) {
        (at, "")
    } else {
        let note = " (a symlink git records, mode 120000, checked out here as a plain file)";
        let Ok(text) = urzua_io::index_link_text(repo_root, rel) else {
            return LinkTarget {
                held_as_file: note,
                ..unresolved("a target git's index could not give".to_string())
            };
        };
        let text = text.trim_end_matches('\n');
        let mut lexical = repo_root.join(rel.parent().unwrap_or(Path::new("")));
        for part in Path::new(text).components() {
            match part {
                std::path::Component::ParentDir => {
                    lexical.pop();
                }
                std::path::Component::CurDir => {}
                other => lexical.push(other),
            }
        }
        match lexical.canonicalize() {
            Ok(_) => (lexical, note),
            Err(_) => {
                let rel_text = lexical
                    .strip_prefix(repo_root)
                    .map_or_else(|_| text.to_string(), |r| r.display().to_string());
                return LinkTarget {
                    held_as_file: note,
                    ..unresolved(format!("{rel_text}, a path that does not resolve here"))
                };
            }
        }
    };
    match resolved.canonicalize() {
        Ok(real) => LinkTarget {
            shown: shown(&real),
            folder: real.is_dir(),
            file: real.is_file(),
            held_as_file,
        },
        Err(_) => LinkTarget {
            held_as_file,
            ..unresolved("a path that does not resolve here".to_string())
        },
    }
}

/// Whether `path` itself is a symbolic link, read without following it.
fn is_link(path: &Path) -> bool {
    std::fs::read_link(path).is_ok()
}

/// Each declared record directory, or directory above one inside the
/// repository, that is a symlink, on disk or in git's index (a checkout with
/// `core.symlinks` false holds a plain file there), once each: git tracks the
/// link and none of the records behind it, so without this they would leave
/// the corpus with nothing reported.
fn linked_record_dirs(
    root: &Path,
    index_symlinks: &HashSet<PathBuf>,
    config: &Config,
    shown: &dyn Fn(&Path) -> String,
) -> Vec<urzua_core::rules::EscapingRecord> {
    let mut linked: Vec<PathBuf> = Vec::new();
    for dir in record_dirs(config) {
        let mut prefix = PathBuf::new();
        for part in dir.components() {
            let std::path::Component::Normal(part) = part else {
                break;
            };
            prefix.push(part);
            if is_link(&root.join(&prefix)) || index_symlinks.contains(&prefix) {
                if !linked.contains(&prefix) {
                    linked.push(prefix.clone());
                }
                break;
            }
        }
    }
    linked.sort();
    linked
        .into_iter()
        .map(|rel| {
            let link = link_target(root, &rel, shown);
            urzua_core::rules::EscapingRecord {
                reason: format!(
                    "to {}{}, and it is a record directory or holds one: every record under it is read through the link or not at all, where no gate on {} looks (a record is read where it is tracked, never through a link)",
                    link.shown,
                    link.held_as_file,
                    rel.display()
                ),
                path: rel,
            }
        })
        .collect()
}

pub(crate) fn load_records(
    repo_root: &Path,
    discovered: &[PathBuf],
    staged_deletions: &std::collections::HashSet<PathBuf>,
    config: &Config,
) -> Result<(Vec<Record>, HashMap<PathBuf, String>), String> {
    let mut records = Vec::new();
    let mut full_text = HashMap::new();
    let mut unreadable: Vec<String> = Vec::new();
    // Sorted, not `config.record_types`' own HashMap order: a cross-type ID
    // collision's first-seen-wins index slot (`build_index_reporting_collisions`)
    // would otherwise depend on the per-process hash-map seed, so which of
    // two colliding records other rules resolve against could flip between
    // runs of the same unchanged corpus.
    let type_names = config.sorted_type_names();
    for type_name in type_names {
        let type_config = &config.record_types[type_name];
        let model = resolved_model(type_name, type_config)?;
        for rel_path in discovered {
            // This directory, not this subtree (RFC-35). Prefix matching let
            // two types claim one record whenever their dirs nested, which no
            // schema rule resolved -- and four heuristics accreted in `init`
            // guessing what an adopter meant by the overlap. A directory is a
            // type; `docs/rfc` holds RFCs.
            if !type_governs(type_config, rel_path) {
                continue;
            }
            let full_path = repo_root.join(rel_path);
            match urzua_io::read_to_string(&full_path) {
                Ok(content) => {
                    let type_prefix = type_config
                        .prefix
                        .clone()
                        .unwrap_or_else(|| type_name.to_ascii_uppercase());
                    records.push(Record::parse_with_model(
                        rel_path.clone(),
                        type_name.clone(),
                        &content,
                        type_config.header_shape,
                        type_prefix,
                        &model,
                    ));
                    full_text.insert(rel_path.clone(), content);
                }
                // A record the tool cannot read is not a record that passes:
                // dropping it shrank the corpus with nothing in the report to
                // show a file had gone missing (BUG-76). A staged deletion is
                // the one legitimate absence, and only git can say which
                // absences those are -- treating every `NotFound` as one let an
                // unstaged `rm` shrink the corpus in silence (BUG-82).
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound
                        && staged_deletions.contains(rel_path) =>
                {
                    continue
                }
                Err(e) => unreadable.push(format!("{}: {e}", rel_path.display())),
            }
        }
    }
    if !unreadable.is_empty() {
        return Err(format!(
            "could not read {} tracked record(s): {}",
            unreadable.len(),
            unreadable.join("; ")
        ));
    }

    // The core opens no file, so the Done-means items of an opted-in type are
    // read here and handed to it on each record (`ADR-96`).
    urzua_core::rules::attach_done_items(&mut records, config, &full_text);
    Ok((records, full_text))
}

/// One warning naming the tracked records that are missing from the working
/// tree and not staged for deletion. They are judged as removed; the notice is
/// what keeps that from being silent.
pub(crate) fn missing_record_notices(missing: &std::collections::HashSet<PathBuf>) -> Vec<Notice> {
    if missing.is_empty() {
        return Vec::new();
    }
    let mut paths: Vec<String> = missing.iter().map(|p| p.display().to_string()).collect();
    paths.sort();
    let shown = paths.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    let more = paths.len().saturating_sub(5);
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: crate::NOTICE_MISSING_RECORD.to_string(),
        message: format!(
            "{} tracked record(s) are missing from the working tree and not staged for deletion, so they are judged as removed: {shown}{}; `git rm` them to record the deletion, or `git checkout` them to restore",
            paths.len(),
            if more > 0 { format!(" and {more} more") } else { String::new() }
        ),
        detail: None,
    }]
}

/// Record files that exist on disk directly in a record type's directories but
/// that git does not track, by identifier (`BUG-13`). Discovery reads only
/// tracked and staged files (`ADR-6`), so a reference to a record drafted but
/// not yet `git add`ed resolves to nothing; this is the on-disk fact that lets
/// a rule say so, supplied here because `urzua-core` touches no filesystem.
/// Read with the loader's own identity rules. A file that cannot be read yields
/// no entry: the hint is lost and the reference reads as missing, as before.
pub(crate) fn untracked_records(
    repo_root: &Path,
    config: &Config,
    tracked: &[PathBuf],
) -> urzua_core::rules::UntrackedRecords {
    let tracked: std::collections::HashSet<&Path> = tracked.iter().map(PathBuf::as_path).collect();
    let mut on_disk: Vec<PathBuf> = Vec::new();
    for type_config in config.record_types.values() {
        for dir in type_config.all_dirs() {
            let Ok(files) = files_in_record_dir(repo_root, dir, type_config.walks_beneath()) else {
                continue;
            };
            on_disk.extend(
                files
                    .into_iter()
                    .filter(|rel| !tracked.contains(rel.as_path())),
            );
        }
    }
    on_disk.sort();
    on_disk.dedup();
    let Ok((records, _)) = load_records(
        repo_root,
        &on_disk,
        &std::collections::HashSet::new(),
        config,
    ) else {
        return Default::default();
    };
    records
        .iter()
        .filter_map(|record| {
            urzua_core::rules::record_id(record)
                .map(|id| (urzua_core::values::RecordId::new(&id), record.path.clone()))
        })
        .collect()
}

/// Parses `content` as the record at `rel_path` would be loaded, though the
/// file need not exist: the type is the one whose directory holds the path,
/// under the same filename rules `load_records` applies. For the proposed
/// content `fix --stdin-path` judges (`MILE-159`).
pub(crate) fn parse_prospective_record(
    config: &Config,
    rel_path: &Path,
    content: &str,
) -> Result<Record, String> {
    for type_name in config.sorted_type_names() {
        let type_config = &config.record_types[type_name];
        if !type_config.governs_path(rel_path) {
            continue;
        }
        let model = resolved_model(type_name, type_config)?;
        let type_prefix = type_config
            .prefix
            .clone()
            .unwrap_or_else(|| type_name.to_ascii_uppercase());
        let mut record = Record::parse_with_model(
            rel_path.to_path_buf(),
            type_name.clone(),
            content,
            type_config.header_shape,
            type_prefix,
            &model,
        );
        urzua_core::rules::attach_done_items_to(&mut record, config, content);
        return Ok(record);
    }
    Err(format!(
        "no record type governs {} (a record type governs the .md files directly in its `dir`, or beneath it when declared `recursive`, other than excluded and underscore-prefixed names; under `layout: folder`, the `entry` file of each folder in its `dir`)",
        rel_path.display()
    ))
}

/// `p` (absolute, or relative to the working directory) as a repo-relative
/// path, without requiring that it exist: with `..` taken off the text, or,
/// where that leaves the repository, as the kernel walks it
/// (`repo_path::name`).
pub(crate) fn relative_to_root(
    repo_root: &std::path::Path,
    p: &std::path::Path,
) -> Result<PathBuf, String> {
    crate::repo_path::name(repo_root, p)
        .ok_or_else(|| format!("{} is outside the repository", p.display()))
}

/// Restrict discovered files to those under any of the requested paths,
/// relative to `repo_root`. Empty `requested` means no restriction -- the
/// existing "check everything" behavior when no path argument is given.
///
/// BUG-0001: `check`'s `paths` argument was previously used only to locate
/// the repo root, never to filter which files were actually examined --
/// `check docs/adr/` and `check docs/` returned identical results. Caught
/// by hand while exercising a genuinely narrower path for the first time;
/// no existing test used anything but `check docs/`, so nothing exercised
/// the narrower case at all.
/// The requested paths as repository-relative prefixes. Separated from the file
/// filtering because a finding is scoped by the path it names, which may be a
/// file no type owns and git does not track (BUG-67).
pub(crate) fn relative_scopes(
    repo_root: &Path,
    requested: &[PathBuf],
) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for p in requested {
        let canonical = p
            .canonicalize()
            .map_err(|e| format!("could not resolve {}: {e}", p.display()))?;
        let relative = canonical
            .strip_prefix(repo_root)
            .map_err(|_| format!("{} is outside the repository", p.display()))?
            .to_path_buf();
        out.push(relative);
    }
    Ok(out)
}

/// A directly-named file outside `tracked` (`BUG-24`): an explicit argv path
/// is "used as given" (SPEC-2), but only when it names one file precisely --
/// a directory argument still respects the tracked-only sweep
/// (`an_untracked_scratch_file_is_never_examined`, `ADR-6`). Additive to the
/// tracked sweep, never a replacement of it (`BUG-60`).
pub(crate) fn resolve_argv_overrides(
    repo_root: &Path,
    requested_scopes: &[PathBuf],
    tracked: &[PathBuf],
) -> Result<Vec<PathBuf>, String> {
    let tracked: std::collections::HashSet<&PathBuf> = tracked.iter().collect();
    requested_scopes
        .iter()
        .filter(|scope| !tracked.contains(scope))
        .filter_map(|scope| {
            let full = repo_root.join(scope);
            // `symlink_metadata`, not `metadata`: harmless either way in
            // practice, since `scope` already came through `relative_scopes`'
            // own `canonicalize()`, which resolves every symlink before this
            // function ever runs (`BUG-127`, investigated and found
            // unreachable through the only real call site).
            match std::fs::symlink_metadata(&full) {
                Ok(meta) if meta.is_file() => Some(Ok(scope.clone())),
                Ok(_) => None,
                Err(e) => Some(Err(format!("could not stat {}: {e}", full.display()))),
            }
        })
        .collect()
}

/// Takes the caller's already-resolved scopes rather than a raw path list
/// and re-deriving them: this and `check.rs`'s own `requested_scopes` used to
/// call `relative_scopes` independently on the same `paths`, each doing one
/// `canonicalize()` per argument -- the same filesystem work twice for one
/// invocation.
pub(crate) fn scope_to_requested_paths(
    discovered: &[PathBuf],
    relative_scopes: &[PathBuf],
) -> Vec<PathBuf> {
    if relative_scopes.is_empty() {
        return discovered.to_vec();
    }

    discovered
        .iter()
        .filter(|d| relative_scopes.iter().any(|s| d.starts_with(s)))
        .cloned()
        .collect()
}

/// Which records have at least one `Realized-by` locator that changed, per
/// git history, since the `Realized-by` line was last touched (ADR-0032).
/// The one piece of I/O `embodiment_consistency` needs but can't do itself
/// -- computed here and handed in as plain data, same shape as `full_text`.
pub(crate) fn compute_drifted_records(
    repo_root: &Path,
    records: &[Record],
    config: &Config,
) -> DriftedRecords {
    let cache = urzua_io::BlameCache::new(repo_root);
    compute_drifted_records_at(
        repo_root,
        records,
        config,
        urzua_io::now_unix(),
        None,
        &cache,
    )
}

/// Drift for proposed content not yet on disk: `proposed` is blamed in place
/// of the working-tree file, so an unchanged `Realized-by` line keeps its
/// commit and an edited one counts as touched now (`MILE-159`).
pub(crate) fn compute_drifted_records_for_content(
    repo_root: &Path,
    records: &[Record],
    config: &Config,
    proposed: &str,
) -> DriftedRecords {
    let cache = urzua_io::BlameCache::new(repo_root);
    compute_drifted_records_at(
        repo_root,
        records,
        config,
        urzua_io::now_unix(),
        Some(proposed),
        &cache,
    )
}

/// The records whose locators drifted. `drifted` holds those with drift
/// outside `drift_grace_days`; `fresh` holds those whose only drift is inside
/// the window, which the rules treat as not drifted yet still never
/// contradict (`MILE-129`). The two sets are disjoint.
#[derive(Default)]
pub(crate) struct DriftedRecords {
    pub(crate) drifted: HashSet<PathBuf>,
    pub(crate) fresh: HashSet<PathBuf>,
    /// For each `fresh` record, the Unix time its earliest held-back drift
    /// leaves the grace window: from then on the drift is reported. Read by
    /// [`grace_notice`].
    pub(crate) fresh_until: HashMap<PathBuf, i64>,
    /// `drift_grace_days` as declared, when it is.
    pub(crate) grace_days: Option<u32>,
    /// Every locator that drifted (or, inside the window, would have), per
    /// record, in the order the record cites them: what a renewal's per-category
    /// drift policy judges (`ADR-97`, amendment of 2026-11-09).
    pub(crate) locators: HashMap<PathBuf, Vec<urzua_core::reverify::LocatorDrift>>,
    /// Git failures met while computing drift, deduplicated. A failure is a
    /// record git could not judge, never "no drift" (`MILE-159`).
    pub(crate) git_problems: Vec<String>,
    /// The repository is a shallow clone, detected once per run: the history
    /// drift reads is truncated, so a zero here proves nothing (`MILE-159`).
    pub(crate) shallow: bool,
    /// Records that carry a `Realized-by` locator and have no git history (an
    /// untracked or staged-new file, or an unborn `HEAD`), so there is no date
    /// to judge their locator against (`ADR-92` clause 7). Not drift, and not
    /// "no drift": disclosed by [`no_history_notice`].
    pub(crate) no_history: HashSet<PathBuf>,
    /// For each record with drifted or held-back locators, the commit that last
    /// changed each (`None` when git could not say): what a `drift_baseline`
    /// attributes the drift to (`MILE-49`).
    pub(crate) causes: HashMap<PathBuf, Vec<DriftCause>>,
    /// The identity of each locator that drifted outside every grace window,
    /// per record: its category, its text before the anchor and its anchor, so
    /// a pin edited since a baseline is a different locator (`MILE-49`).
    pub(crate) drifted_identities: HashMap<PathBuf, HashSet<String>>,
}

/// What one drifted or held-back locator is attributed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DriftCause {
    /// The commit that last touched the cited file (the newest of a directory
    /// or glob's files).
    pub(crate) commit: Option<String>,
    /// Drifted outside every grace window, so it is reported unless baselined.
    pub(crate) confirmed: bool,
}

/// Notice subject for git trouble in the drift computation (`MILE-159`).
pub(crate) const NOTICE_DRIFT_GIT: &str = "embodiment-drift-git";

/// The notices a drift computation owes the reader: one for a shallow clone,
/// one summarizing git failures (the first few named, the rest counted).
pub(crate) fn drift_notices(shallow: bool, problems: &[String]) -> Vec<urzua_core::report::Notice> {
    use urzua_core::report::{Notice, NoticeSeverity};
    let mut out = Vec::new();
    if shallow {
        out.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: NOTICE_DRIFT_GIT.to_string(),
            message: "the repository is a shallow clone, so the git history that embodiment drift reads is truncated: a result of no drift cannot be trusted (fetch full history, e.g. `git fetch --unshallow`)".to_string(),
            detail: Some(std::collections::BTreeMap::from([(
                urzua_core::report::DETAIL_SHALLOW.to_string(),
                urzua_core::report::DetailValue::Text("true".to_string()),
            )])),
        });
    }
    if !problems.is_empty() {
        const SHOWN: usize = 3;
        let shown = problems
            .iter()
            .take(SHOWN)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let more = problems.len().saturating_sub(SHOWN);
        out.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: NOTICE_DRIFT_GIT.to_string(),
            message: format!(
                "{} git call(s) failed while computing embodiment drift, so the affected record(s) were not judged for drift: {shown}{}",
                problems.len(),
                if more > 0 {
                    format!(" (and {more} more)")
                } else {
                    String::new()
                }
            ),
            detail: None,
        });
    }
    out
}

/// Notice subject for the records drift could not judge for want of history
/// (`ADR-92` clause 7).
pub(crate) const NOTICE_UNTRACKED_NOT_DRIFT_JUDGED: &str = "discovery.untracked-not-drift-judged";

/// Notice subject for the untracked records a run did not examine (`ADR-92`
/// clause 4).
pub(crate) const NOTICE_UNTRACKED_SKIPPED: &str = urzua_core::report::NOTICE_UNTRACKED_SKIPPED;

/// The most untracked paths the skipped notice names; the count says the rest.
const SKIPPED_SHOWN: usize = 20;

/// The info notice for records with a locator and no history, which drift did
/// not judge (`ADR-92` clause 7). Present only when there are some, so it is
/// the count and not a standing line.
pub(crate) fn no_history_notice(
    no_history: &HashSet<PathBuf>,
) -> Option<urzua_core::report::Notice> {
    if no_history.is_empty() {
        return None;
    }
    let n = no_history.len();
    Some(urzua_core::report::Notice {
        severity: urzua_core::report::NoticeSeverity::Info,
        subject: NOTICE_UNTRACKED_NOT_DRIFT_JUDGED.to_string(),
        message: format!(
            "{n} record{} with a Realized-by locator {} no git history (untracked or not yet committed), so embodiment drift did not judge {}: a record is judged once it has a commit",
            if n == 1 { "" } else { "s" },
            if n == 1 { "has" } else { "have" },
            if n == 1 { "it" } else { "them" },
        ),
        detail: None,
    })
}

/// Notice subject for drift held back by `drift_grace_days`.
pub(crate) const NOTICE_DRIFT_IN_GRACE: &str = "embodiment-drift-in-grace";

/// The info notice for drift the grace window is holding back: how many
/// records `embodiment.consistency` would report once the window ends (a record
/// it would not judge, or whose stated state would still agree, is not counted:
/// see [`urzua_core::rules::held_back_drift_that_would_report`]), the date the earliest leaves the window (the first day it is
/// reported) and at most [`SKIPPED_SHOWN`] record ids, so the first error is
/// never the first sign. `None` with no grace window or nothing held back.
/// The date is in UTC and follows `--as-of` through the drift computation.
pub(crate) fn grace_notice(
    drift: &DriftedRecords,
    records: &[Record],
    config: &Config,
    back_pointed: &urzua_core::rules::BackPointerEvidence,
) -> Option<urzua_core::report::Notice> {
    use urzua_core::report::DetailValue;
    let days = drift.grace_days?;
    let reported = urzua_core::rules::held_back_drift_that_would_report(
        records,
        config,
        &drift.fresh,
        back_pointed,
    );
    let counted: HashMap<&PathBuf, i64> = drift
        .fresh_until
        .iter()
        .filter(|(p, _)| reported.contains(*p))
        .map(|(p, t)| (p, *t))
        .collect();
    let earliest = counted.values().min().copied()?;
    let date = urzua_io::date_of_unix(earliest)?;
    let mut ids: Vec<String> = counted.keys().map(|p| p.display().to_string()).collect();
    ids.sort();
    let n = ids.len();
    ids.truncate(SKIPPED_SHOWN);
    let mut detail = std::collections::BTreeMap::new();
    detail.insert("count".to_string(), DetailValue::Text(n.to_string()));
    detail.insert("earliest".to_string(), DetailValue::Text(date.clone()));
    detail.insert(
        "drift_grace_days".to_string(),
        DetailValue::Text(days.to_string()),
    );
    detail.insert("records".to_string(), DetailValue::List(ids));
    Some(urzua_core::report::Notice {
        severity: urzua_core::report::NoticeSeverity::Info,
        subject: NOTICE_DRIFT_IN_GRACE.to_string(),
        message: format!(
            "{n} record{} cite{} a file that changed after the pin and {} held back by drift_grace_days ({days}); the first window ends on {date} UTC and a run after that instant reports it",
            if n == 1 { "" } else { "s" },
            if n == 1 { "s" } else { "" },
            if n == 1 { "is" } else { "are" },
        ),
        detail: Some(detail),
    })
}

/// The warning naming urzua's temporary files that git tracks or has staged. None
/// is ever a record, so nothing else would name them. `git add -A` during a write
/// stages a running command's file, so the message does not call it left behind.
pub(crate) fn temporary_tracked_notice(
    discovered: &urzua_io::DiscoveredFiles,
) -> Option<urzua_core::report::Notice> {
    let tracked: Vec<String> = discovered
        .paths
        .iter()
        .filter(|p| urzua_io::is_temporary(p) && !discovered.staged_deletions.contains(*p))
        .map(|p| p.display().to_string())
        .collect();
    (!tracked.is_empty()).then(|| urzua_core::report::Notice {
        severity: urzua_core::report::NoticeSeverity::Warning,
        subject: crate::NOTICE_TEMPORARY_TRACKED.to_string(),
        message: format!(
            "git tracks or has staged {} temporary file(s) of an urzua command that was stopped or is still writing: {}. Make sure that no urzua command is running here. Then take each out with `git rm --cached` and delete it; none is a record",
            tracked.len(),
            tracked.join(", ")
        ),
        detail: Some(std::collections::BTreeMap::from([(
            "files".to_string(),
            urzua_core::report::DetailValue::List(tracked),
        )])),
    })
}

/// The info notice naming the untracked records a run skipped (`ADR-92`
/// clause 4): at most [`SKIPPED_SHOWN`] paths, and the count. `None` when there
/// are none.
pub(crate) fn skipped_untracked_notice(skipped: &[PathBuf]) -> Option<urzua_core::report::Notice> {
    if skipped.is_empty() {
        return None;
    }
    let n = skipped.len();
    let shown: Vec<String> = skipped
        .iter()
        .take(SKIPPED_SHOWN)
        .map(|p| p.display().to_string())
        .collect();
    let more = n.saturating_sub(SKIPPED_SHOWN);
    Some(urzua_core::report::Notice {
        severity: urzua_core::report::NoticeSeverity::Info,
        subject: NOTICE_UNTRACKED_SKIPPED.to_string(),
        message: format!(
            "{n} untracked record{} under a declared record directory {} not examined: {}{}; `git add` {} or set `discovery.include_untracked: true` to examine untracked records",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
            shown.join(", "),
            if more > 0 {
                format!(" (and {more} more)")
            } else {
                String::new()
            },
            if n == 1 { "it" } else { "them" },
        ),
        detail: Some(std::collections::BTreeMap::from([(
            "records".to_string(),
            urzua_core::report::DetailValue::List(skipped.iter().map(|p| p.display().to_string()).collect()),
        )])),
    })
}

/// `git blame` for many (path, line) pairs at once: one blame per distinct
/// file, on a few threads, then every line is read from the cache (`MILE-159`).
/// Results come back in input order.
fn blame_lines_parallel(
    cache: &urzua_io::BlameCache,
    work: &[(PathBuf, usize)],
    proposed: Option<&str>,
) -> Vec<Result<Option<String>, String>> {
    cache.prefetch(work, proposed);
    work.iter()
        .map(|(p, l)| cache.commit_for_line(p, *l, proposed))
        .collect()
}

/// The seconds in one day, for the `MILE-129` day-denominated options.
const DAY_SECS: i64 = 86_400;

/// Records `e` once: a git failure is reported a single time however many
/// lines met it.
fn note_problem(problems: &mut Vec<String>, e: String) {
    if !problems.contains(&e) {
        problems.push(e);
    }
}

/// The claims of `record` whose locators are judged for drift: its evidence
/// field's value with that field's line, then each valid Done-means item
/// clause (`ADR-96` section 5). A claim's locators drift against the commit
/// that last touched the claim's own line.
fn drift_claims(config: &Config, record: &Record) -> Vec<(usize, String)> {
    let locator_field = rules::relation_field_name(
        config,
        &record.record_type,
        urzua_core::config::RelationRole::EmbodimentLocator,
    );
    let mut claims = Vec::new();
    if let (Some(value), Some(line)) = (
        record.header.get(locator_field),
        record
            .header
            .fields
            .iter()
            .find(|f| f.key.as_str() == locator_field)
            .map(|f| f.line),
    ) {
        claims.push((line, value.to_string()));
    }
    if let Some(items) = &record.items {
        for clause in items
            .items
            .iter()
            .filter_map(|i| i.evidence.as_ref())
            .filter(|c| c.valid)
        {
            claims.push((clause.line, clause.text.clone()));
        }
    }
    claims
}

/// What judging one locator decided.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Judged {
    /// The locator did not drift.
    Next,
    /// Only a grace window or a declared audit date holds its drift back; the
    /// Unix time the drift leaves the window.
    Fresh(i64),
    /// The locator drifted outside the grace window.
    Drifted,
}

/// The state of one drift computation: what it reads, what it memoizes across
/// the whole corpus and what it has found.
struct DriftJudge<'a> {
    repo_root: &'a Path,
    config: &'a Config,
    now_unix: i64,
    grace_secs: Option<i64>,
    audit_field: Option<&'a str>,
    texts: crate::file_texts::FileTexts,
    locator_opts: rules::LocatorExistsOpts,
    cache: &'a urzua_io::BlameCache,
    // A locator cited by several records (a shared implementation module, a
    // shared test file) would otherwise re-run the same `git log`/`merge-base`
    // subprocess once per citing record -- both memoized here across the
    // whole corpus (`BUG-135`).
    last_commit_for_path: HashMap<PathBuf, Option<String>>,
    strictly_before: HashMap<(String, String), bool>,
    claim_opts: rules::ClaimExpiredOpts,
    /// The end of the newest day on which a `Re-verified` row of the record
    /// being judged acknowledged the drift of each locator it names, by name
    /// (`category:locator` or `category:ID`); set per record.
    acknowledged_until: HashMap<String, i64>,
    /// Judge without reading any acknowledgement: what drifted, whether or not
    /// a renewal acknowledged it (the drift a row is checked against).
    ignore_acknowledgements: bool,
    /// The name of each drifted or held-back locator, by record.
    names: HashMap<PathBuf, HashSet<String>>,
    /// The identity (`locator_identity`) of each drifted or held-back locator,
    /// by record, and whether it drifted outside every grace window.
    identities: HashMap<PathBuf, HashMap<String, bool>>,
    /// The id a cited file has as a record, by path; `None` for a file that is
    /// no record.
    cited_ids: HashMap<String, Option<String>>,
    drifted: HashSet<PathBuf>,
    fresh: HashSet<PathBuf>,
    fresh_until: HashMap<PathBuf, i64>,
    locators: HashMap<PathBuf, Vec<urzua_core::reverify::LocatorDrift>>,
    no_history: HashSet<PathBuf>,
    causes: HashMap<PathBuf, Vec<DriftCause>>,
    problems: Vec<String>,
}

impl<'a> DriftJudge<'a> {
    fn new(
        repo_root: &'a Path,
        config: &'a Config,
        now_unix: i64,
        cache: &'a urzua_io::BlameCache,
    ) -> Self {
        let consistency = config.rules.get(rules::RULE_EMBODIMENT_CONSISTENCY);
        DriftJudge {
            repo_root,
            config,
            now_unix,
            grace_secs: consistency
                .and_then(|s| s.drift_grace_days)
                .map(|d| i64::from(d) * DAY_SECS),
            audit_field: consistency
                .and_then(|s| s.drift_audit_field.as_deref())
                .map(str::trim),
            texts: crate::file_texts::FileTexts::new(repo_root.to_path_buf(), config),
            locator_opts: config.rule_opts(rules::RULE_EMBODIMENT_LOCATOR_EXISTS),
            cache,
            last_commit_for_path: HashMap::new(),
            strictly_before: HashMap::new(),
            claim_opts: config.rule_opts(rules::RULE_EMBODIMENT_CLAIM_EXPIRED),
            acknowledged_until: HashMap::new(),
            ignore_acknowledgements: false,
            names: HashMap::new(),
            identities: HashMap::new(),
            cited_ids: HashMap::new(),
            drifted: HashSet::new(),
            fresh: HashSet::new(),
            fresh_until: HashMap::new(),
            locators: HashMap::new(),
            no_history: HashSet::new(),
            causes: HashMap::new(),
            problems: Vec::new(),
        }
    }

    // Implements: ADR-67 (the grace window)
    /// Inside the window, so not yet drift. A declared audit date replaces the
    /// cited file's last change as where the window counts from. An undatable
    /// commit is never held back: the window only ever suppresses what it can
    /// prove is fresh.
    fn held_back(&self, audit_time: Option<i64>, commit: &str) -> Option<i64> {
        let grace = self.grace_secs?;
        let from = match audit_time {
            Some(t) => t,
            None => self.cache.commit_unix_time(commit)?,
        };
        (self.now_unix - from < grace).then_some(from + grace)
    }

    /// Records `record` as holding fresh drift that leaves the window at
    /// `leaves`; the earliest of a record's held-back drifts stands.
    fn hold_back(&mut self, record: &Record, leaves: i64) {
        self.fresh.insert(record.path.clone());
        self.fresh_until
            .entry(record.path.clone())
            .and_modify(|t| *t = (*t).min(leaves))
            .or_insert(leaves);
    }

    // Implements: ADR-97 (the drift-policy amendment: an acknowledged renewal
    // resets the reference point of the acknowledged locators)
    /// For each locator a `Re-verified` row of `record` in the tool's shape
    /// acknowledged, the end of the newest day of such a row that names it.
    /// A repository that declares no acknowledging category reads no file.
    fn acknowledged_through(&self, record: &Record) -> HashMap<String, i64> {
        use urzua_core::config::DriftPolicy;
        let mut through = HashMap::new();
        if self.ignore_acknowledgements
            || !self
                .claim_opts
                .drift
                .values()
                .any(|p| *p == DriftPolicy::Acknowledge)
        {
            return through;
        }
        let Ok(content) = urzua_io::read_to_string(&self.repo_root.join(&record.path)) else {
            return through;
        };
        for ack in urzua_core::reverify::acknowledgements(
            &content,
            &self.config.revision_log_id(&record.record_type),
            &self.config.revision_log_shape(&record.record_type),
        ) {
            let Ok(day) = rules::date_unix(&ack.date) else {
                continue;
            };
            // A row dated after the evaluation date attests nothing yet.
            if day > self.now_unix {
                continue;
            }
            for name in ack.names {
                let end = through.entry(name).or_insert(i64::MIN);
                *end = (*end).max(day + DAY_SECS);
            }
        }
        through
    }

    /// How a row names `parsed` under `category`: a cited record by its id, any
    /// other file by its locator (without a pin), as `urzua reverify` writes it.
    fn locator_name(&mut self, category: &str, parsed: &urzua_core::locator::Locator) -> String {
        let id = self
            .cited_ids
            .entry(parsed.path.clone())
            .or_insert_with(|| {
                parse_prospective_record(self.config, Path::new(&parsed.path), "")
                    .ok()
                    .and_then(|r| rules::record_id(&r))
            })
            .clone();
        match id {
            Some(id) => format!("{category}:{id}"),
            None => format!("{category}:{}", parsed.display()),
        }
    }

    /// Whether the drift of an unpinned `parsed` locator of `category` last
    /// changed in `locator_commit` was acknowledged by a renewal: the category
    /// acknowledges drift and a row names this very locator for a day on or
    /// after the change. A pinned locator needs no such reading: the renewal
    /// moved its pin.
    fn acknowledged(
        &mut self,
        category: &str,
        parsed: &urzua_core::locator::Locator,
        locator_commit: &str,
    ) -> bool {
        use urzua_core::config::DriftPolicy;
        if self.claim_opts.drift_policy(category) != DriftPolicy::Acknowledge
            || self.acknowledged_until.is_empty()
        {
            return false;
        }
        let name = self.locator_name(category, parsed);
        self.acknowledged_until
            .get(&name)
            .zip(self.cache.commit_unix_time(locator_commit))
            .is_some_and(|(until, changed)| changed < *until)
    }

    /// Judges every claim of `record`; `references` holds each claim's blame, in
    /// order. Every claim's blame is consumed whether or not an earlier claim
    /// already drifted the record.
    fn judge_record(
        &mut self,
        record: &Record,
        claims: &[(usize, String)],
        references: Vec<Option<Result<Option<String>, String>>>,
    ) {
        // Implements: ADR-67 (the audit anchor)
        // A declared, well-formed last-audit date replaces the cited file's
        // last change as where the window counts from; a malformed one is
        // reported by the rule and falls back to the file (`MILE-166`).
        let audit_time = self
            .audit_field
            .and_then(|f| record.header.get(f))
            .and_then(|v| rules::audit_date_at(v, self.now_unix).ok());
        self.acknowledged_until = self.acknowledged_through(record);
        for ((_, realized_by_value), reference) in claims.iter().zip(references) {
            let reference_commit = match reference {
                Some(Ok(Some(c))) => c,
                Some(Err(e)) => {
                    note_problem(&mut self.problems, e);
                    continue;
                }
                // No history for the line: nothing to judge, and said so
                // (`ADR-92` clause 7).
                Some(Ok(None)) => {
                    self.no_history.insert(record.path.clone());
                    continue;
                }
                _ => continue,
            };
            // An all-zero hash is a line the proposed content changed or added: it
            // is touched now, so no locator can have moved since (`MILE-159`).
            if reference_commit.bytes().all(|b| b == b'0') {
                continue;
            }
            for entry in urzua_core::locator::realized_by_evidence(
                realized_by_value,
                &self.config.embodiment,
            ) {
                // A locator that does not parse is `embodiment.locator-exists`' finding.
                let Ok(parsed) = entry.parsed else { continue };
                // A commit anchor is reserved for MILE-84 and is reported by
                // `embodiment.locator-exists` as unsupported; it is not judged
                // for drift on the file's history either.
                if matches!(parsed.anchor, Some(urzua_core::locator::Anchor::Commit(_))) {
                    continue;
                }
                // Every locator is judged, not only up to the first drift: the
                // renewal's drift policy is per category (`ADR-97` amendment).
                let verdict =
                    self.judge_locator(&parsed, &entry.category, &reference_commit, audit_time);
                if verdict != Judged::Next {
                    let covered = self.covered_files(&parsed).map(|(_, files)| files);
                    let commit = self.last_commit(&PathBuf::from(&parsed.path), covered.as_deref());
                    self.causes
                        .entry(record.path.clone())
                        .or_default()
                        .push(DriftCause {
                            commit,
                            confirmed: verdict == Judged::Drifted,
                        });
                }
                self.note(record, &entry.category, &parsed, verdict);
            }
        }
    }

    /// The files a directory or glob locator covers (`BUG-176`). A kind the
    /// config does not declare is not judged this way: `embodiment.locator-exists`
    /// reports it and drift is read from the path's history as before.
    fn covered_files(
        &self,
        parsed: &urzua_core::locator::Locator,
    ) -> Option<(LocatorKind, Vec<String>)> {
        if parsed.scope.is_some() {
            return None;
        }
        self.texts
            .locator_files(&parsed.path)
            .ok()
            .and_then(|m| Some((m.kind?, m.files)))
            .filter(|(kind, _)| {
                *kind != LocatorKind::File && self.locator_opts.locator_kinds.contains(kind)
            })
    }

    /// Records the verdict on `parsed` for `record`: the record is drifted or
    /// fresh, and the locator is kept with its category.
    fn note(
        &mut self,
        record: &Record,
        category: &str,
        parsed: &urzua_core::locator::Locator,
        verdict: Judged,
    ) {
        let verdict_confirmed = verdict == Judged::Drifted;
        match verdict {
            Judged::Next => return,
            Judged::Fresh(leaves) => self.hold_back(record, leaves),
            Judged::Drifted => {
                self.drifted.insert(record.path.clone());
            }
        }
        let name = self.locator_name(category, parsed);
        let confirmed = verdict_confirmed;
        *self
            .identities
            .entry(record.path.clone())
            .or_default()
            .entry(locator_identity(category, parsed))
            .or_insert(false) |= confirmed;
        self.names
            .entry(record.path.clone())
            .or_default()
            .insert(name);
        let drift = urzua_core::reverify::LocatorDrift {
            category: category.to_string(),
            locator: parsed.display(),
        };
        let known = self.locators.entry(record.path.clone()).or_default();
        if !known.contains(&drift) {
            known.push(drift);
        }
    }

    fn judge_locator(
        &mut self,
        parsed: &urzua_core::locator::Locator,
        category: &str,
        reference_commit: &str,
        audit_time: Option<i64>,
    ) -> Judged {
        use urzua_core::locator::Anchor;
        let covered = self.covered_files(parsed);
        if let Some((kind, files)) = &covered {
            // Nothing matched, or a pin the config does not allow on this
            // kind, is `embodiment.locator-exists`' finding.
            if files.is_empty()
                || (parsed.anchor.is_some() && !self.locator_opts.pinnable.contains(kind))
            {
                return Judged::Next;
            }
        }
        match &parsed.anchor {
            Some(Anchor::Pin(pinned)) if parsed.scope.is_some() || covered.is_some() => {
                self.judge_span_pin(parsed, pinned, audit_time)
            }
            Some(Anchor::Pin(pinned)) => self.judge_file_pin(parsed, pinned, audit_time),
            _ => self.judge_history(
                parsed,
                category,
                covered.as_ref().map(|(_, files)| files.as_slice()),
                reference_commit,
                audit_time,
            ),
        }
    }

    /// Drifted, or fresh when only a declared audit date inside the window
    /// holds a scoped pin back.
    fn judge_span_pin(
        &mut self,
        parsed: &urzua_core::locator::Locator,
        pinned: &str,
        audit_time: Option<i64>,
    ) -> Judged {
        // Implements: ADR-74 (a scoped pin drifts on its span's hash)
        // The file's last commit says nothing about the scope, so there
        // is no file-based grace window: only a declared audit date can
        // hold a scoped pin back. A directory or glob pin is held back
        // the same way (`BUG-176`).
        let urzua_core::fix::PinRead::Current { hash, .. } =
            crate::pins::read_pin(self.repo_root, self.config, &self.texts, parsed)
        else {
            // A scope that does not resolve is reported by the rule and
            // not also judged for drift.
            return Judged::Next;
        };
        if hash != pinned {
            let audited_until = match (audit_time, self.grace_secs) {
                (Some(t), Some(grace)) if self.now_unix - t < grace => Some(t + grace),
                _ => None,
            };
            return if let Some(leaves) = audited_until {
                Judged::Fresh(leaves)
            } else {
                Judged::Drifted
            };
        }
        Judged::Next
    }

    fn judge_file_pin(
        &mut self,
        parsed: &urzua_core::locator::Locator,
        pinned: &str,
        audit_time: Option<i64>,
    ) -> Judged {
        // Implements: ADR-67 (a pin drifts on its content hash)
        // A pin replaces the git-history heuristic for this locator.
        let locator_path = PathBuf::from(&parsed.path);
        let current = urzua_io::sha256_hex_of_file(&self.repo_root.join(&locator_path));
        let changed = current.is_some_and(|c| c != pinned);
        let held_until = if changed {
            self.last_commit(&locator_path, None)
                .and_then(|commit| self.held_back(audit_time, &commit))
        } else {
            None
        };
        if changed && held_until.is_none() {
            return Judged::Drifted;
        }
        if let Some(leaves) = held_until {
            return Judged::Fresh(leaves);
        }
        Judged::Next
    }

    /// An unpinned locator: drifted when its path (the newest of the covered
    /// files, for a directory or glob) was committed to after the claim's line.
    fn judge_history(
        &mut self,
        parsed: &urzua_core::locator::Locator,
        category: &str,
        covered: Option<&[String]>,
        reference_commit: &str,
        audit_time: Option<i64>,
    ) -> Judged {
        let locator_path = PathBuf::from(&parsed.path);
        let Some(locator_commit) = self.last_commit(&locator_path, covered) else {
            return Judged::Next;
        };
        let key = (reference_commit.to_string(), locator_commit.clone());
        let drifted_pair = match self.strictly_before.get(&key) {
            Some(known) => *known,
            None => {
                let answer = urzua_io::commit_strictly_before(
                    self.repo_root,
                    reference_commit,
                    &locator_commit,
                )
                .unwrap_or_else(|e| {
                    note_problem(&mut self.problems, e);
                    false
                });
                self.strictly_before.insert(key, answer);
                answer
            }
        };
        if !drifted_pair || self.acknowledged(category, parsed, &locator_commit) {
            return Judged::Next;
        }
        if let Some(leaves) = self.held_back(audit_time, &locator_commit) {
            Judged::Fresh(leaves)
        } else {
            Judged::Drifted
        }
    }

    /// The last commit touching `locator_path` (the newest among `covered`
    /// when given), asked of git once per path.
    fn last_commit(&mut self, locator_path: &Path, covered: Option<&[String]>) -> Option<String> {
        if let Some(known) = self.last_commit_for_path.get(locator_path) {
            return known.clone();
        }
        let commit = match covered {
            Some(files) => {
                let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
                urzua_io::last_commit_for_paths(self.repo_root, &files)
            }
            None => urzua_io::last_commit_for_path(self.repo_root, locator_path),
        }
        .unwrap_or_else(|e| {
            note_problem(&mut self.problems, e);
            None
        });
        self.last_commit_for_path
            .insert(locator_path.to_path_buf(), commit.clone());
        commit
    }
}

/// [`compute_drifted_records`] with the clock supplied. Two opt-in refinements
/// (`MILE-129`), both off unless declared: a locator carrying a `@sha256:` pin
/// drifts when its current content hash differs (and only then, whatever git
/// history says), and `drift_grace_days` holds back a locator whose last
/// commit is newer than the window.
pub(crate) fn compute_drifted_records_at(
    repo_root: &Path,
    records: &[Record],
    config: &Config,
    now_unix: i64,
    proposed: Option<&str>,
    cache: &urzua_io::BlameCache,
) -> DriftedRecords {
    let mut judge = DriftJudge::new(repo_root, config, now_unix, cache);
    let shallow = match urzua_io::is_shallow_repository(repo_root) {
        Ok(b) => b,
        Err(e) => {
            note_problem(&mut judge.problems, e);
            false
        }
    };
    // One blame per claim, run up front (the per-record loop below stays
    // sequential and cheap).
    let work: Vec<(PathBuf, usize)> = records
        .iter()
        .flat_map(|r| {
            drift_claims(config, r)
                .into_iter()
                .map(move |(line, _)| (r.path.clone(), line))
        })
        .collect();
    let mut blames = blame_lines_parallel(cache, &work, proposed).into_iter();
    for record in records {
        let claims = drift_claims(config, record);
        if claims.is_empty() {
            continue;
        }
        let references: Vec<_> = claims.iter().map(|_| blames.next()).collect();
        judge.judge_record(record, &claims, references);
    }
    // Confirmed drift outranks fresh drift on the same record.
    let DriftJudge {
        drifted,
        mut fresh,
        mut fresh_until,
        locators,
        no_history,
        causes,
        problems,
        identities,
        ..
    } = judge;
    fresh.retain(|path| !drifted.contains(path));
    fresh_until.retain(|path, _| fresh.contains(path));
    DriftedRecords {
        drifted,
        fresh,
        fresh_until,
        grace_days: config
            .rules
            .get(rules::RULE_EMBODIMENT_CONSISTENCY)
            .and_then(|s| s.drift_grace_days),
        locators,
        git_problems: problems,
        shallow,
        no_history,
        causes,
        drifted_identities: identities
            .into_iter()
            .map(|(path, ids)| {
                let drifted = ids.into_iter().filter(|(_, d)| *d).map(|(id, _)| id);
                (path, drifted.collect())
            })
            .collect(),
    }
}

/// What makes one cited locator the same locator across two copies of a
/// record: its category, its text before the anchor and its anchor.
fn locator_identity(category: &str, parsed: &urzua_core::locator::Locator) -> String {
    format!("{category}|{}|{:?}", parsed.spelling, parsed.anchor)
}

/// The records a `drift_baseline` split (`MILE-49`).
pub(crate) struct BaselineSplit {
    /// The record existed at the ref and every drifted locator had drifted there.
    pub(crate) pre_existing: Vec<PathBuf>,
    /// The record is newer than the ref, or some drifted locator is new or was
    /// changed after it, or git could not say.
    pub(crate) introduced: Vec<PathBuf>,
}

/// Holds out of `drift.drifted` the records whose drift was already there at
/// the baseline: each is judged as it stood at the ref. A record is
/// pre-existing only when it existed at the ref, every locator that drifts now
/// is the same locator (same category, spelling and pin) that its copy at the
/// ref cited and drifted, judged by [`base_drift_identities`] with the ref as
/// the base, and its file was not changed since (a file changed after the ref
/// is introduced drift, even where an earlier change had already drifted it).
/// A record added after the ref, one whose pin was edited or renewed since, and
/// a commit git cannot place are all introduced, never pre-existing. A
/// held-out record moves to `drift.fresh`, the set that computes to its tier
/// and also accepts a stated drift state, so it agrees with either and no
/// finding is made (`MILE-49`, `ADR-91` amendment of 2026-11-13).
pub(crate) fn apply_drift_baseline(
    drift: &mut DriftedRecords,
    repo_root: &Path,
    config: &Config,
    baseline_commit: &str,
) -> BaselineSplit {
    let mut at_or_before: HashMap<String, bool> = HashMap::new();
    let cache = urzua_io::BlameCache::new(repo_root);
    let now = urzua_io::now_unix();
    let mut paths: Vec<PathBuf> = drift.drifted.iter().cloned().collect();
    paths.sort();
    let (mut pre_existing, mut introduced) = (Vec::new(), Vec::new());
    for path in paths {
        let confirmed: Vec<Option<String>> = drift
            .causes
            .get(&path)
            .map(|c| {
                c.iter()
                    .filter(|c| c.confirmed)
                    .map(|c| c.commit.clone())
                    .collect()
            })
            .unwrap_or_default();
        let file_old = !confirmed.is_empty()
            && confirmed.iter().all(|commit| {
                let Some(commit) = commit else { return false };
                *at_or_before.entry(commit.clone()).or_insert_with(|| {
                    commit == baseline_commit
                        || urzua_io::commit_strictly_before(repo_root, commit, baseline_commit)
                            .unwrap_or_else(|e| {
                                note_problem(&mut drift.git_problems, e);
                                false
                            })
                })
            });
        let old = file_old && {
            let now_ids = drift.drifted_identities.get(&path);
            match urzua_io::read_at_commit_if_present(repo_root, baseline_commit, &path) {
                Ok(Some(text)) => base_drift_identities(
                    repo_root,
                    config,
                    baseline_commit,
                    &path,
                    &text,
                    now,
                    &cache,
                )
                .is_some_and(|then| {
                    now_ids
                        .is_some_and(|ids| !ids.is_empty() && ids.iter().all(|i| then.contains(i)))
                }),
                Ok(None) => false,
                Err(e) => {
                    note_problem(&mut drift.git_problems, e.to_string());
                    false
                }
            }
        };
        if old {
            drift.drifted.remove(&path);
            drift.fresh.insert(path.clone());
            pre_existing.push(path);
        } else {
            introduced.push(path);
        }
    }
    BaselineSplit {
        pre_existing,
        introduced,
    }
}

/// The locators of the merge base's copy of a record (`base_text`) that had
/// drifted, by name, whether or not a renewal acknowledged them: the claim's
/// lines are dated as of `base_commit`, the cited files' history is read as it
/// stands. What `embodiment.claim-renewal-unattested` checks a drift
/// acknowledgement a branch added against. `None` when the copy does not
/// parse as a record.
pub(crate) fn compute_base_drift(
    repo_root: &Path,
    config: &Config,
    base_commit: &str,
    path: &Path,
    base_text: &str,
    now_unix: i64,
    cache: &urzua_io::BlameCache,
) -> Option<HashSet<String>> {
    let (mut judge, record) = judge_base_copy(
        repo_root,
        config,
        base_commit,
        path,
        base_text,
        now_unix,
        cache,
    )?;
    Some(judge.names.remove(&record.path).unwrap_or_default())
}

/// The identities (`locator_identity`) of the locators the base's copy of a
/// record cited that had drifted, as `compute_base_drift` judges them: what a
/// `drift_baseline` compares the current drift against, so a pin edited since
/// the ref is a different locator from the one that drifted at it.
pub(crate) fn base_drift_identities(
    repo_root: &Path,
    config: &Config,
    base_commit: &str,
    path: &Path,
    base_text: &str,
    now_unix: i64,
    cache: &urzua_io::BlameCache,
) -> Option<HashSet<String>> {
    let (mut judge, record) = judge_base_copy(
        repo_root,
        config,
        base_commit,
        path,
        base_text,
        now_unix,
        cache,
    )?;
    let ids = judge.identities.remove(&record.path).unwrap_or_default();
    Some(ids.into_keys().collect())
}

/// Judges the base's copy of a record with its claim lines dated as of
/// `base_commit`, acknowledgements ignored.
fn judge_base_copy<'a>(
    repo_root: &'a Path,
    config: &'a Config,
    base_commit: &str,
    path: &Path,
    base_text: &str,
    now_unix: i64,
    cache: &'a urzua_io::BlameCache,
) -> Option<(DriftJudge<'a>, Record)> {
    let record = parse_prospective_record(config, path, base_text).ok()?;
    let claims = drift_claims(config, &record);
    let references = claims
        .iter()
        .map(|(line, _)| {
            Some(urzua_io::commit_for_line_at_rev(
                repo_root,
                base_commit,
                path,
                *line,
            ))
        })
        .collect();
    let mut judge = DriftJudge::new(repo_root, config, now_unix, cache);
    judge.ignore_acknowledgements = true;
    judge.judge_record(&record, &claims, references);
    Some((judge, record))
}

/// Whole days since each record's `Realized-by` line was last touched
/// (`MILE-129`), for `claim_max_age_days`. Empty unless that option is set,
/// so a repository that never opted in pays for no extra `git blame`.
pub(crate) fn compute_claim_ages(
    records: &[Record],
    config: &Config,
    now_unix: i64,
    cache: &urzua_io::BlameCache,
) -> (HashMap<PathBuf, u64>, Vec<String>) {
    let mut ages = HashMap::new();
    let mut problems: Vec<String> = Vec::new();
    if config
        .rules
        .get(rules::RULE_EMBODIMENT_CONSISTENCY)
        .and_then(|s| s.claim_max_age_days)
        .is_none()
    {
        return (ages, problems);
    }
    let work: Vec<(PathBuf, usize)> = records
        .iter()
        .filter_map(|record| {
            let locator_field = rules::relation_field_name(
                config,
                &record.record_type,
                urzua_core::config::RelationRole::EmbodimentLocator,
            );
            let field = record
                .header
                .fields
                .iter()
                .find(|f| f.key.as_str() == locator_field)?;
            Some((record.path.clone(), field.line))
        })
        .collect();
    for ((path, _), commit) in work.iter().zip(blame_lines_parallel(cache, &work, None)) {
        let commit = match commit {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(e) => {
                note_problem(&mut problems, e);
                continue;
            }
        };
        let Some(time) = cache.commit_unix_time(&commit) else {
            continue;
        };
        ages.insert(
            path.clone(),
            u64::try_from((now_unix - time) / DAY_SECS).unwrap_or(0),
        );
    }
    (ages, problems)
}

/// The claim measures and the drift of `records` from one blame per file
/// (`urzua reverify`).
pub(crate) fn measure_claims_and_drift(
    repo_root: &Path,
    records: &[Record],
    config: &Config,
    now_unix: i64,
) -> (ClaimMeasures, DriftedRecords) {
    let cache = urzua_io::BlameCache::new(repo_root);
    let measures = compute_claim_measures(records, config, now_unix, &cache);
    let drift = compute_drifted_records_at(
        repo_root,
        records,
        config,
        urzua_io::now_unix(),
        None,
        &cache,
    );
    (measures, drift)
}

/// What `embodiment.claim-expired` is handed beyond the records (`ADR-97`):
/// the commit time of each record's `Realized-by` line, the seed of its
/// first-cycle offset, and the git problems met.
#[derive(Default)]
pub(crate) struct ClaimMeasures {
    pub line_times: HashMap<PathBuf, i64>,
    pub seeds: HashMap<PathBuf, u64>,
    pub problems: Vec<String>,
}

/// The first 8 bytes of the SHA-256 of a `Stable-Id`, as a big-endian number
/// (`ADR-97` section 2): the whole of a record's offset seed.
pub(crate) fn offset_seed(stable_id: &str) -> u64 {
    let hex = urzua_io::sha256_hex_of_str(stable_id.trim());
    u64::from_str_radix(&hex[..16], 16).unwrap_or(0)
}

/// Measures the records `embodiment.claim-expired` judges. A record with a
/// valid audit date is dated by it and costs no `git blame`, as the rule reads.
pub(crate) fn compute_claim_measures(
    records: &[Record],
    config: &Config,
    now_unix: i64,
    cache: &urzua_io::BlameCache,
) -> ClaimMeasures {
    let opts: rules::ClaimExpiredOpts = config.rule_opts(rules::RULE_EMBODIMENT_CLAIM_EXPIRED);
    let mut out = ClaimMeasures::default();
    let mut work: Vec<(PathBuf, usize)> = Vec::new();
    for record in records
        .iter()
        .filter(|r| opts.periods.iter().any(|p| p.record_type == r.record_type))
    {
        if let Some(id) = record.header.get_reserved("Stable-Id") {
            out.seeds.insert(record.path.clone(), offset_seed(id));
        }
        let audited = opts
            .anchor_field
            .as_deref()
            .and_then(|f| record.header.get(f))
            .and_then(|v| rules::date_unix(v).ok())
            .is_some_and(|unix| unix.div_euclid(DAY_SECS) <= now_unix.div_euclid(DAY_SECS));
        if audited {
            continue;
        }
        let locator_field = rules::relation_field_name(
            config,
            &record.record_type,
            urzua_core::config::RelationRole::EmbodimentLocator,
        );
        if let Some(line) = rules::evidence_anchor_line(record, locator_field) {
            work.push((record.path.clone(), line));
        }
    }
    let commits = blame_lines_parallel(cache, &work, None);
    for ((path, _), commit) in work.into_iter().zip(commits) {
        match commit {
            // An all-zero hash is a line not committed yet: touched now.
            Ok(Some(commit)) if commit.chars().all(|c| c == '0') => {
                out.line_times.insert(path, now_unix);
            }
            Ok(Some(commit)) => {
                if let Some(time) = cache.commit_unix_time(&commit) {
                    out.line_times.insert(path, time);
                }
            }
            Ok(None) => {}
            Err(e) => note_problem(&mut out.problems, e),
        }
    }
    out
}

/// [`read_files_under`] for entries that are a prefix or a glob (`MILE-158`):
/// the boundary rule's paths.
pub(crate) fn read_files_matching(
    repo_root: &std::path::Path,
    discovered: &urzua_io::DiscoveredFiles,
    entries: &[String],
    rule: &str,
) -> Result<Vec<rules::PublishedFile>, String> {
    read_files_where(repo_root, discovered, rule, |path| {
        entries
            .iter()
            .any(|entry| rules::path_matches_entry(path, entry))
    })
}

fn read_files_where(
    repo_root: &std::path::Path,
    discovered: &urzua_io::DiscoveredFiles,
    rule: &str,
    wanted: impl Fn(&std::path::Path) -> bool,
) -> Result<Vec<rules::PublishedFile>, String> {
    Ok(read_files_for_scope(repo_root, discovered, rule, wanted, None)?.0)
}

/// What a path-scoped read keeps (`MILE-207`): the files under a requested
/// path, and the others whose back-pointer comments cite a record in scope.
pub(crate) struct ScopeNeed<'a> {
    pub scoped: &'a rules::ScopedRead,
    /// The identifiers of the records in scope, as the index keys them.
    pub ids: &'a HashSet<urzua_core::values::RecordId>,
    pub prefixes: &'a [String],
    pub vocab: &'a rules::BackPointerVocab,
    /// Read the files under a requested path (the rule judges them).
    pub reported: bool,
    /// Read the other files citing a record in scope (evidence, decisions).
    pub cited: bool,
}

/// [`read_files_where`] with an optional scope. Without one every wanted file
/// is read. With one, a file that exists is read, kept when `need` wants it,
/// and otherwise left out and returned among the unread paths, so a population
/// can still count it and a declared path still sees it covered.
fn read_files_for_scope(
    repo_root: &std::path::Path,
    discovered: &urzua_io::DiscoveredFiles,
    rule: &str,
    wanted: impl Fn(&std::path::Path) -> bool,
    need: Option<&ScopeNeed>,
) -> Result<(Vec<rules::PublishedFile>, Vec<PathBuf>), String> {
    let mut out = Vec::new();
    let mut unread = Vec::new();
    for path in &discovered.paths {
        if discovered.staged_deletions.contains(path) || !wanted(path) {
            continue;
        }
        let full = repo_root.join(path);
        let meta = match std::fs::symlink_metadata(&full) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{rule}: could not stat {}: {e}", full.display())),
        };
        let content = if meta.is_file() {
            match urzua_io::read_to_string(&full) {
                Ok(text) => Some(text),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => None,
                Err(e) => return Err(format!("{rule}: could not read {}: {e}", full.display())),
            }
        } else {
            None
        };
        if let Some(need) = need {
            let keep = if need.scoped.reports(path) {
                need.reported
            } else {
                need.cited
                    && content.as_deref().is_some_and(|t| {
                        rules::cites_any_record(t, need.prefixes, need.ids, need.vocab)
                    })
            };
            if !keep {
                unread.push(path.clone());
                continue;
            }
        }
        out.push(rules::PublishedFile {
            path: path.clone(),
            content,
        });
    }
    Ok((out, unread))
}

pub(crate) use rules::BackPointerSources;

/// Reads the back-pointer sources, or `None` when the rule is absent or off:
/// evidence is collected only while the rule is enabled, so a repository that
/// never opted in pays for no scan and sees no change in `Embodiment`.
pub(crate) fn read_back_pointer_sources(
    repo_root: &Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &Config,
    need: Option<&ScopeNeed>,
) -> Result<Option<BackPointerSources>, String> {
    read_sources_for_rule(
        repo_root,
        discovered,
        config,
        rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION,
        need,
    )
}

/// The same read for `embodiment.back-pointer-decision-accepted`, which
/// declares its own `back_pointer_paths` (`MILE-133`).
pub(crate) fn read_decision_gate_sources(
    repo_root: &Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &Config,
    need: Option<&ScopeNeed>,
) -> Result<Option<BackPointerSources>, String> {
    read_sources_for_rule(
        repo_root,
        discovered,
        config,
        rules::RULE_EMBODIMENT_BACK_POINTER_DECISION_ACCEPTED,
        need,
    )
}

/// The source files `code.dangling-bug-reference` reads (`MILE-108`): those
/// under its `back_pointer_paths` with one of its `extensions`. Only these are
/// read, so the rule costs nothing on a file it was not asked about.
pub(crate) fn read_code_citation_sources(
    repo_root: &Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &Config,
    scoped: Option<&rules::ScopedRead>,
) -> Result<Option<BackPointerSources>, String> {
    const RULE: &str = rules::RULE_CODE_DANGLING_BUG_REFERENCE;
    let Some(setting) = config
        .rules
        .get(RULE)
        .filter(|s| s.level != urzua_core::config::RuleLevel::Off)
    else {
        return Ok(None);
    };
    let (Some(paths), Some(extensions)) = (&setting.back_pointer_paths, &setting.extensions) else {
        return Ok(None);
    };
    // This rule judges each comment in the files it reads and no evidence comes
    // of them, so a path scope reads only the files under a requested path.
    let (ids, prefixes) = (HashSet::new(), Vec::new());
    let vocab = rules::back_pointer_vocab(config);
    let need = scoped.map(|scoped| ScopeNeed {
        scoped,
        ids: &ids,
        prefixes: &prefixes,
        vocab: &vocab,
        reported: true,
        cited: false,
    });
    let (files, unread) = read_files_for_scope(
        repo_root,
        discovered,
        RULE,
        |path| {
            paths.iter().any(|e| rules::path_is_published(path, e))
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| extensions.iter().any(|x| x == e))
        },
        need.as_ref(),
    )?;
    Ok(Some(BackPointerSources {
        files,
        back_pointer_paths: paths.clone(),
        test_paths: Vec::new(),
        scoped: scoped.map(|s| rules::ScopedRead {
            unread,
            ..s.clone()
        }),
    }))
}

/// The root documents `document.resolution` reads (`MILE-37`): the tracked
/// files its `documents` option names exactly. A path scope reads them all and
/// reports only the findings under the requested paths.
pub(crate) fn read_document_sources(
    repo_root: &Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &Config,
) -> Result<Option<BackPointerSources>, String> {
    const RULE: &str = rules::RULE_DOCUMENT_RESOLUTION;
    let Some(documents) = config
        .rules
        .get(RULE)
        .filter(|s| s.level != urzua_core::config::RuleLevel::Off)
        .and_then(|s| s.documents.clone())
    else {
        return Ok(None);
    };
    let (files, _) = read_files_for_scope(
        repo_root,
        discovered,
        RULE,
        |path| documents.iter().any(|d| path == Path::new(d)),
        None,
    )?;
    Ok(Some(BackPointerSources {
        files,
        back_pointer_paths: documents,
        test_paths: Vec::new(),
        scoped: None,
    }))
}

fn read_sources_for_rule(
    repo_root: &Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &Config,
    rule: &str,
    need: Option<&ScopeNeed>,
) -> Result<Option<BackPointerSources>, String> {
    let Some(source_paths) = config
        .rules
        .get(rule)
        .filter(|s| s.level != urzua_core::config::RuleLevel::Off)
        .and_then(|s| s.back_pointer_paths.clone())
    else {
        return Ok(None);
    };
    let test_paths = config
        .rules
        .get(rule)
        .and_then(|s| s.test_paths.clone())
        .unwrap_or_default();
    let (files, unread) = read_files_for_scope(
        repo_root,
        discovered,
        rule,
        |path| {
            source_paths
                .iter()
                .any(|entry| rules::path_is_published(path, entry))
        },
        need,
    )?;
    Ok(Some(BackPointerSources {
        files,
        back_pointer_paths: source_paths,
        test_paths,
        scoped: need.map(|n| rules::ScopedRead {
            unread,
            ..n.scoped.clone()
        }),
    }))
}

// ---- Claim and index readers (the filesystem side of claim.status-agreement and index.freshness) ----

/// Whether an already-resolved (canonicalized) path stays inside the
/// repository -- the one containment test every `claim_paths` check needs,
/// so a future change to the policy (e.g. `BUG-117`'s reflexive-`starts_with`
/// case) has one place to land. Both `resolve_inside_repo`, below, and the
/// pre-flight `claim_paths` validation in `run` call this rather than each
/// inlining `starts_with`.
pub(crate) fn path_is_inside_repo(
    repo_canonical: &std::path::Path,
    resolved: &std::path::Path,
) -> bool {
    resolved.starts_with(repo_canonical)
}

/// Canonicalizes `candidate` and confirms it stays inside `repo_canonical` --
/// the one check `claim_paths`' directory and file branches both need, so a
/// future change to the symlink/containment policy has one place to land
/// rather than two that can drift apart.
pub(crate) fn resolve_inside_repo(
    repo_canonical: &std::path::Path,
    candidate: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let resolved = candidate.canonicalize().map_err(|e| {
        format!(
            "claim_paths: could not resolve {}: {e}",
            candidate.display()
        )
    })?;
    if !path_is_inside_repo(repo_canonical, &resolved) {
        return Err(format!(
            "claim_paths: {} resolves outside the repository",
            candidate.display()
        ));
    }
    Ok(resolved)
}

/// The `.md` claim files below `dir`, at any depth, sorted. Nothing is skipped
/// on error; a link is followed only where it stays inside the repository.
fn claim_markdown_paths(
    repo_canonical: &std::path::Path,
    dir: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    // `claim_paths` is a path *prefix*, so the claims may sit any depth
    // below it: reading one level deep made a nested layout report a clean
    // run over an empty claim list (BUG-63).
    //
    // Nothing here is skipped on error. A claim the rule could not read is
    // a claim it did not check, and continuing past it reports agreement
    // over an incomplete corpus -- the failure this whole rule exists to
    // prevent, arrived at from the inside.
    let mut paths = Vec::new();
    // A link may point anywhere inside the repository -- declaring
    // `claims/x -> shared` is the author saying claims also live there,
    // the same thing the declared root already does (BUG-85). What it may
    // not do is point at an *ancestor* of the prefix: that sweeps the whole
    // tree, so files never declared as claims produced blocking findings
    // under paths that do not exist (BUG-88).
    let prefix_canonical = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let mut visited: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    visited.insert(prefix_canonical.clone());
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .map_err(|e| format!("claim_paths: could not read {}: {e}", current.display()))?;
        for entry in entries {
            let path = entry
                .map_err(|e| {
                    format!(
                        "claim_paths: could not read an entry of {}: {e}",
                        current.display()
                    )
                })?
                .path();
            // `symlink_metadata`: a link is never descended into. A link to
            // an ancestor gives an unbounded walk that leaves the declared
            // prefix entirely -- measured at 904 files read, from other
            // repositories on disk (BUG-69).
            // A link is never *descended* into -- a link to an ancestor
            // gives an unbounded walk outside the declared prefix (BUG-69)
            // -- but a linked file is still read. `symlink_metadata`'s
            // `is_file()` is false for a link whatever it points at, so
            // testing it alone dropped a symlinked claim in silence, in a
            // walk that aborts on every other failure (BUG-75).
            // `symlink_metadata` first, so a dangling link is a named
            // error rather than a silent skip.
            std::fs::symlink_metadata(&path)
                .map_err(|e| format!("claim_paths: could not stat {}: {e}", path.display()))?;
            let target = std::fs::metadata(&path)
                .map_err(|e| format!("claim_paths: could not resolve {}: {e}", path.display()))?;
            if target.is_dir() {
                // Followed only where it stays inside the repository, which
                // is the same test the declared root gets: rejecting every
                // link made the two paths disagree about one symlink
                // (BUG-85). `visited` is what actually stops the unbounded
                // walk a link to an ancestor produces (BUG-69).
                let resolved = resolve_inside_repo(repo_canonical, &path)?;
                // `starts_with` is reflexive (`BUG-117`): a link resolving
                // to exactly the prefix root, not a genuine ancestor,
                // causes no unbounded walk -- `visited` (seeded with the
                // prefix root before this loop starts) already dedupes it
                // silently below.
                if resolved != prefix_canonical && prefix_canonical.starts_with(&resolved) {
                    return Err(format!(
                        "claim_paths: {} resolves to an ancestor of the declared prefix, which would read the whole tree",
                        path.display()
                    ));
                }
                if visited.insert(resolved) {
                    pending.push(path);
                }
            } else if target.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            {
                // A linked file is read, so its *target* must also stay
                // inside the repository: a symlink named `.md` otherwise
                // feeds an arbitrary file on the machine to the claim
                // scanner, and its contents steer the findings.
                resolve_inside_repo(repo_canonical, &path)?;
                paths.push(path);
            }
        }
    }
    // Sorted so a finding's order does not depend on the filesystem.
    paths.sort();
    Ok(paths)
}

/// Reads the files a repository pointed `claim.status-agreement` at. Kept in
/// the CLI because `urzua-core` is pure (ADR-5) -- the rule is given file
/// contents, never a path to open.
pub(crate) fn read_claim_files(
    repo_root: &std::path::Path,
    prefixes: &[String],
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let repo_canonical = repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf());
    for prefix in prefixes {
        let dir = repo_root.join(prefix);
        // An absent prefix is not an unreadable one. Git keeps no empty
        // directory, so a declared `.changeset` ceases to exist the moment a
        // release consumes the last fragment, and treating that as an I/O
        // failure took the whole command down. The caller reports the absence
        // as a `Notice`; there is simply nothing here to read.
        //
        // `try_exists`, not `exists`: the latter swallows every error into
        // `false`, including a permission failure on an ancestor, which would
        // silently read this claim path as absent rather than unreadable --
        // the caller's guard makes the same distinction for the same reason.
        match dir.try_exists() {
            Ok(false) => continue,
            Ok(true) => {}
            Err(e) => {
                return Err(format!(
                    "claim_paths: could not check {}: {e}",
                    dir.display()
                ))
            }
        }
        let paths = claim_markdown_paths(&repo_canonical, &dir)?;
        for path in paths {
            let content = urzua_io::read_to_string(&path)
                .map_err(|e| format!("claim_paths: could not read {}: {e}", path.display()))?;
            let shown = path
                .strip_prefix(repo_root)
                .unwrap_or(&path)
                .display()
                .to_string();
            out.push((shown, content));
        }
    }
    Ok(out)
}

/// Reads the index artifacts `index.freshness` compares (`MILE-139`), in the
/// CLI because `urzua-core` is pure (`ADR-5`). A missing file and one that is
/// not text are handed over as such, never as empty. A path that resolves
/// outside the repository, or any other I/O failure, aborts: an artifact the
/// rule could not read is one it did not compare.
pub(crate) fn read_index_artifacts(
    repo_root: &std::path::Path,
    specs: &[urzua_core::config::IndexSpec],
) -> Result<Vec<rules::IndexArtifact>, String> {
    let repo_canonical = repo_root
        .canonicalize()
        .map_err(|e| format!("index.freshness: could not resolve the repository root: {e}"))?;
    let mut out = Vec::new();
    for spec in specs {
        let full = repo_root.join(&spec.path);
        let content = match full.canonicalize() {
            Ok(resolved) if !path_is_inside_repo(&repo_canonical, &resolved) => {
                return Err(format!(
                    "index.freshness: {} resolves outside the repository",
                    spec.path
                ))
            }
            Ok(resolved) => match urzua_io::read_to_string(&resolved) {
                Ok(text) => rules::IndexContent::Text(text),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                    rules::IndexContent::NotText
                }
                Err(_) if resolved.is_dir() => rules::IndexContent::NotText,
                Err(e) => {
                    return Err(format!(
                        "index.freshness: could not read {}: {e}",
                        spec.path
                    ))
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => rules::IndexContent::Missing,
            Err(e) => {
                return Err(format!(
                    "index.freshness: could not resolve {}: {e}",
                    spec.path
                ))
            }
        };
        out.push(rules::IndexArtifact {
            spec: spec.clone(),
            content,
        });
    }
    Ok(out)
}

/// Reads the declared override log for `override.unreviewed` (`MILE-188`), in
/// the CLI because `urzua-core` is pure (`ADR-5`). Only read when the rule is
/// enabled. A missing file and one that is not text are handed over as such,
/// never as empty; a path resolving outside the repository, or any other I/O
/// failure, aborts, since a log the rule could not read is one it did not judge.
pub(crate) fn read_override_log(
    repo_root: &std::path::Path,
    config: &Config,
) -> Result<Option<rules::OverrideLog>, String> {
    let enabled = config
        .rules
        .get(rules::RULE_OVERRIDE_UNREVIEWED)
        .is_some_and(|s| s.level != urzua_core::config::RuleLevel::Off);
    let (true, Some(path)) = (enabled, &config.override_log) else {
        return Ok(None);
    };
    let repo_canonical = repo_root
        .canonicalize()
        .map_err(|e| format!("override.unreviewed: could not resolve the repository root: {e}"))?;
    let content = match repo_root.join(path).canonicalize() {
        Ok(resolved) if !path_is_inside_repo(&repo_canonical, &resolved) => {
            return Err(format!(
                "override.unreviewed: {path} resolves outside the repository"
            ))
        }
        Ok(resolved) => match urzua_io::read_to_string(&resolved) {
            Ok(text) => rules::OverrideLogContent::Text(text),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                rules::OverrideLogContent::NotText
            }
            Err(_) if resolved.is_dir() => rules::OverrideLogContent::NotText,
            Err(e) => return Err(format!("override.unreviewed: could not read {path}: {e}")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => rules::OverrideLogContent::Missing,
        Err(e) => {
            return Err(format!(
                "override.unreviewed: could not resolve {path}: {e}"
            ))
        }
    };
    Ok(Some(rules::OverrideLog {
        path: path.clone(),
        content,
    }))
}

/// What the fetched pull-request refs hold for the ids `added_ids` names
/// (`ADR-93`, `identity.open-pr-collision`): every ref under `refs/urzua/pr`, and,
/// for each file directly in a declared record directory on one whose id is in
/// `added_ids`, its path and `Stable-Id`. One `for-each-ref` and one `ls-tree` per
/// distinct tip, then a read only of the files that can collide. `check` never
/// fetches, so this reads what is already there.
pub(crate) fn read_pull_ref_claims(
    repo_root: &Path,
    config: &Config,
    added_ids: &HashSet<urzua_core::values::RecordId>,
) -> Result<rules::PullRefClaims, String> {
    let git = |args: &[&str]| urzua_io::git::stdout_in(repo_root, args);
    let listed = git(&[
        "for-each-ref",
        "--format=%(objectname) %(refname)",
        "refs/urzua/pr",
    ])?;
    let mut by_commit: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut refs = Vec::new();
    for line in String::from_utf8_lossy(&listed).lines() {
        if let Some((sha, name)) = line.split_once(' ') {
            by_commit
                .entry(sha.to_string())
                .or_default()
                .push(name.to_string());
            refs.push(name.to_string());
        }
    }
    refs.sort();
    // Only a record the change adds can collide, so with none added the tips
    // need not be listed.
    if added_ids.is_empty() {
        return Ok(rules::PullRefClaims {
            refs,
            holders: Vec::new(),
        });
    }
    let mut dirs: Vec<(String, bool)> = config
        .record_types
        .values()
        .flat_map(|t| t.all_dirs().map(|d| (d.to_string(), t.walks_beneath())))
        .collect();
    dirs.sort();
    dirs.dedup();
    let commits: Vec<String> = by_commit.keys().cloned().collect();
    let listing = urzua_io::files_in_dirs_at_commits(repo_root, &commits, &dirs)?;
    let mut holders = Vec::new();
    let mut ids: HashMap<PathBuf, Option<urzua_core::values::RecordId>> = HashMap::new();
    for (sha, names) in &by_commit {
        for path in listing.get(sha).into_iter().flatten() {
            let path = PathBuf::from(path);
            // The id comes from the filename under the type's own identity grammar,
            // as it does for a record on disk; the content is read only on a match.
            // Most paths repeat across hundreds of tips, and building the grammar is
            // not free, so each path is resolved once.
            let id = ids
                .entry(path.clone())
                .or_insert_with(|| {
                    if !is_governed(config, &path) {
                        return None;
                    }
                    let shell = parse_prospective_record(config, &path, "").ok()?;
                    rules::record_id(&shell).map(|id| urzua_core::values::RecordId::new(&id))
                })
                .clone();
            let Some(id) = id.filter(|id| added_ids.contains(id)) else {
                continue;
            };
            let Ok(content) = urzua_io::read_at_commit(repo_root, sha, &path) else {
                continue;
            };
            let stable_id = parse_prospective_record(config, &path, &content)
                .ok()
                .and_then(|r| r.header.get("Stable-Id").map(|v| v.trim().to_string()));
            for name in names {
                holders.push(rules::PullRefHolder {
                    id: id.clone(),
                    reference: name.clone(),
                    path: path.display().to_string(),
                    stable_id: stable_id.clone(),
                });
            }
        }
    }
    holders.sort_by(|a, b| (&a.reference, &a.path).cmp(&(&b.reference, &b.path)));
    Ok(rules::PullRefClaims { refs, holders })
}
