//! Which pins a change adds or moves match no version of their file
//! (`diff.pin-changed-unattested`, `BUG-334`). A pin that matches the file as
//! it is costs one read of it; git's history is read only for the rest, all of
//! them in one pass.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use urzua_core::config::Config;
use urzua_core::fix::PinRead;
use urzua_core::locator::{self, FileText};
use urzua_core::report::{Notice, NoticeSeverity};
use urzua_core::rules::{self, PinToMatch, PinVersions, UnmatchedPin};
use urzua_io::{BranchFiles, GitChanges};

use crate::file_texts::FileTexts;
use crate::session::Session;

/// A pin that does not match its file as it is now.
struct Pending {
    record: PathBuf,
    found: UnmatchedPin,
}

impl Pending {
    fn pin(&self) -> &PinToMatch {
        &self.found.pin
    }

    fn path(&self) -> &str {
        &self.pin().locator.path
    }

    /// What git is asked for: the path, or the directory a glob starts below.
    fn pathspec(&self) -> String {
        let path = self.path();
        if !rules::is_path_glob(path) {
            return path.to_string();
        }
        let literal = path.split(['*', '?', '[']).next().unwrap_or_default();
        match literal.rsplit_once('/') {
            Some((dir, _)) => dir.to_string(),
            None => ".".to_string(),
        }
    }
}

/// What `diff.pin-changed-unattested` compares the changed pins with. A
/// `proposed` record is an edit not written yet: its pins are compared with the
/// files as they are, and `base_text` is its copy at `HEAD`.
pub(crate) fn load(
    session: &Session,
    changes: &GitChanges,
    base_text: &HashMap<PathBuf, String>,
    proposed: bool,
    notices: &mut Vec<Notice>,
) -> PinVersions {
    let mut out = PinVersions {
        proposed,
        ..Default::default()
    };
    let texts = FileTexts::new(session.repo_root.clone(), &session.config);
    let mut pending = Vec::new();
    for record in &session.records {
        if !changes.changed.contains(&record.path) {
            continue;
        }
        let mut copies: Vec<&str> = base_text
            .get(&record.path)
            .map(String::as_str)
            .into_iter()
            .collect();
        let mut pins = rules::pins_to_match(&session.config, record, &copies);
        let put_back = (proposed && !pins.is_empty())
            .then(|| merge_base_copy(&session.repo_root, &record.path))
            .flatten();
        if let Some(text) = &put_back {
            copies.push(text);
            pins = rules::pins_to_match(&session.config, record, &copies);
        }
        if let Some(text) = put_back {
            out.merge_base.insert(record.path.clone(), text);
        }
        for pin in pins {
            let read =
                crate::pins::read_pin(&session.repo_root, &session.config, &texts, &pin.locator);
            let now = match read {
                PinRead::Current { hash, .. } if hash == pin.hash => continue,
                PinRead::Current { hash, .. } => Some(hash),
                PinRead::Failed(_) | PinRead::Unreadable => None,
            };
            pending.push(Pending {
                record: record.path.clone(),
                found: UnmatchedPin { pin, now },
            });
        }
    }
    if !proposed && !pending.is_empty() {
        match without_history(session, &changes.merge_base, &mut pending) {
            Ok(()) => {}
            Err(why) => {
                notices.push(not_judged(&pending, &why));
                return out;
            }
        }
    }
    for p in pending {
        out.unmatched.entry(p.record).or_default().push(p.found);
    }
    out
}

/// The record as the branch's base on the default remote branch has it.
fn merge_base_copy(repo_root: &Path, path: &Path) -> Option<String> {
    let base =
        urzua_io::resolve_revision(repo_root, crate::commands::evidence_log::DEFAULT_BASE).ok()?;
    let merge_base = urzua_io::merge_base_with_head(repo_root, &base.commit)?;
    urzua_io::read_at_commit(repo_root, &merge_base, path).ok()
}

fn not_judged(pending: &[Pending], why: &str) -> Notice {
    let pins: Vec<String> = pending
        .iter()
        .map(|p| format!("{} ({})", p.record.display(), p.pin().locator.display()))
        .collect();
    Notice {
        severity: NoticeSeverity::Warning,
        subject: rules::RULE_DIFF_PIN_CHANGED_UNATTESTED.to_string(),
        message: format!(
            "{} changed pin(s) do not match their file as it is, and were not judged against its earlier versions: {why}: {}",
            pins.len(),
            pins.join("; ")
        ),
        detail: None,
    }
}

/// Drops from `pending` the pins that match a version of their file at the
/// merge base or at a commit since it. `Err` says why that cannot be told.
fn without_history(
    session: &Session,
    merge_base: &str,
    pending: &mut Vec<Pending>,
) -> Result<(), String> {
    let root = &session.repo_root;
    if urzua_io::branch_history_is_cut(root, merge_base)? {
        return Err("the history between the merge base and HEAD is cut (a shallow clone), so a version they match may be missing; fetch the full history (`git fetch --unshallow`) and run the check again".to_string());
    }
    let specs: BTreeSet<String> = pending.iter().map(Pending::pathspec).collect();
    let specs: Vec<String> = specs.into_iter().collect();
    let files = urzua_io::branch_files(root, merge_base, &specs)?;
    let mut matched = matching_a_file(root, &session.config, pending, &files)?;
    for (i, p) in pending.iter().enumerate() {
        if matched[i] || p.pin().locator.scope.is_some() || files.versions.contains_key(p.path()) {
            continue;
        }
        matched[i] = matches_a_listing(root, p, &files.commits)?;
    }
    let mut keep = matched.iter().map(|m| !m);
    pending.retain(|_| keep.next().unwrap_or(true));
    Ok(())
}

/// Which pins match a version of the one file they name, each object read once.
fn matching_a_file(
    root: &Path,
    config: &Config,
    pending: &[Pending],
    files: &BranchFiles,
) -> Result<Vec<bool>, String> {
    let mut wanted: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, p) in pending.iter().enumerate() {
        for id in files.versions.get(p.path()).into_iter().flatten() {
            wanted.entry(id).or_default().push(i);
        }
    }
    let ids: BTreeSet<String> = wanted.keys().map(|id| id.to_string()).collect();
    let mut matched = vec![false; pending.len()];
    urzua_io::read_objects(root, &ids, |id, bytes| {
        let (mut forms, mut text) = (None, None);
        for &i in &wanted[id] {
            if matched[i] {
                continue;
            }
            let pin = pending[i].pin();
            matched[i] = if pin.locator.scope.is_none() {
                forms
                    .get_or_insert_with(|| urzua_io::sha256_forms(bytes))
                    .contains(&pin.hash)
            } else {
                let text = text.get_or_insert_with(|| match std::str::from_utf8(bytes) {
                    Ok(t) => FileText::Text(t.to_string().into()),
                    Err(_) => FileText::NotUtf8,
                });
                crate::pins::read_scope(config, &pin.locator, text).is_some_and(
                    |read| matches!(read, PinRead::Current { hash, .. } if hash == pin.hash),
                )
            };
        }
    })?;
    Ok(matched)
}

/// Whether a directory or glob pin matches the files it covered in one of
/// `commits`.
fn matches_a_listing(root: &Path, p: &Pending, commits: &[String]) -> Result<bool, String> {
    let mut listings = Vec::new();
    let mut ids = BTreeSet::new();
    for commit in commits {
        let files = urzua_io::files_at(root, commit, &[p.pathspec()])?;
        let tracked: Vec<PathBuf> = files.keys().map(PathBuf::from).collect();
        let covered =
            locator::match_locator_files(p.path(), &tracked, &|f| files.contains_key(f))?.files;
        let listing: Vec<(String, String)> = covered
            .into_iter()
            .map(|f| {
                let id = files[&f].clone();
                (f, id)
            })
            .collect();
        ids.extend(listing.iter().map(|(_, id)| id.clone()));
        listings.push(listing);
    }
    let mut hashes = HashMap::new();
    urzua_io::read_objects(root, &ids, |id, bytes| {
        hashes.insert(id.to_string(), urzua_io::sha256_hex_of_bytes(bytes));
    })?;
    Ok(listings.into_iter().any(|listing| {
        let pairs: Vec<(String, String)> = listing
            .into_iter()
            .map(|(f, id)| (f, hashes[&id].clone()))
            .collect();
        urzua_io::sha256_hex_of_str(&locator::files_pin_text(&pairs)) == p.pin().hash
    }))
}
