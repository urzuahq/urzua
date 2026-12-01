//! A decider's in-session approval as evidence the pull request check can
//! verify. When an approved gated move is written, the harness
//! signs what was approved with the decider's SSH signing key (git's
//! `user.signingkey` under `gpg.format=ssh`) and writes the signature beside
//! the record, under `.urzua/approvals/`, to be committed with it. CI checks
//! the signature against the SSH signing keys the host lists for the login,
//! which the gate action writes into the actors file; urzua fetches nothing.
//!
//! What it proves: the holder of a signing key the host lists for that login
//! signed this exact record content and move. A key held unlocked by an agent
//! on the same machine can be used by an agent there; a presence key (`sk-`
//! type) needs a touch on the device for each signature.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use urzua_core::authority::{Actors, SessionApproval};
use urzua_io::sshsig;

/// Where the attestations live, repository-relative.
pub(crate) const DIR: &str = ".urzua/approvals";
/// More than this many changed files is not read: each costs an `ssh-keygen`
/// run. Each one past it is reported as not read.
const MAX_FILES: usize = 200;
/// The only kind of approval this build writes or accepts: a move of a
/// record's status field. The field lets another verifier read the same file.
pub(crate) const KIND_STATUS: &str = "status";

/// What the decider signs. Field order is alphabetical so the serialised
/// payload is canonical; the exact signed text is stored, never rebuilt.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Payload {
    pub date: String,
    pub field: String,
    pub from: String,
    pub id: String,
    /// What was approved; [`KIND_STATUS`] is the only kind.
    pub kind: String,
    pub login: String,
    pub nonce: String,
    pub path: String,
    pub schema: u32,
    /// sha256 of the record's whole content as the approved edit writes it,
    /// receipt row included.
    pub sha256: String,
    pub to: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    payload: String,
    signature: String,
}

/// The file name for `id`'s approval `nonce`, when both are plain.
fn file_name(id: &str, nonce: &str) -> Option<String> {
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    (plain(id) && plain(nonce)).then(|| format!("{id}-{nonce}.json"))
}

/// Signs `payload` with the configured key and writes the attestation under
/// `root`: its repository-relative path, or why none was written. Nothing is
/// written unless the signature was made.
pub(crate) fn sign_and_write(root: &Path, payload: &Payload) -> Result<String, String> {
    let key = sshsig::configured_signing_key(root)
        .map_err(|why| format!("no SSH signing key is configured ({why})"))?;
    let name = file_name(&payload.id, &payload.nonce)
        .ok_or("the record id or the approval's nonce is not plain enough to name a file")?;
    let text = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let signature =
        sshsig::sign(&key, sshsig::APPROVAL_NAMESPACE, text.as_bytes()).map_err(|why| {
            format!(
                "the approval could not be signed with {} ({why})",
                key.describe()
            )
        })?;
    let body = serde_json::to_string_pretty(&File {
        payload: text,
        signature,
    })
    .map_err(|e| e.to_string())?;
    let dir = root.join(DIR);
    urzua_io::confine_to_root(root, &dir)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {DIR}: {e}"))?;
    let path = dir.join(&name);
    urzua_io::write_atomic_in(root, &path, &format!("{body}\n"))
        .map_err(|e| format!("could not write {DIR}/{name}: {e}"))?;
    Ok(format!("{DIR}/{name}"))
}

fn keys_for<'a>(actors: &'a Actors, login: &str) -> &'a [String] {
    actors
        .signing_keys
        .iter()
        .find(|(l, _)| l.eq_ignore_ascii_case(login))
        .map_or(&[], |(_, k)| k.as_slice())
}

/// One attestation file read and checked against the head content of the
/// record it names and the login's listed signing keys.
fn read_one(root: &Path, rel: &str, actors: &Actors) -> SessionApproval {
    let mut out = SessionApproval {
        file: rel.to_string(),
        ..SessionApproval::default()
    };
    let reject = |mut out: SessionApproval, why: String| {
        out.rejected = Some(why);
        out
    };
    let full = root.join(rel);
    match std::fs::symlink_metadata(&full) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return reject(out, "it is not a regular file".into()),
        Err(e) => return reject(out, format!("it could not be read ({e})")),
    }
    let Ok(text) = std::fs::read_to_string(&full) else {
        return reject(out, "it could not be read as text".into());
    };
    let file: File = match serde_json::from_str(&text) {
        Ok(f) => f,
        Err(e) => return reject(out, format!("it is not an approval file ({e})")),
    };
    let kind = serde_json::from_str::<serde_json::Value>(&file.payload)
        .ok()
        .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string));
    match kind.as_deref() {
        Some(KIND_STATUS) => {}
        Some(other) => {
            return reject(
                out,
                format!(
                    "it approves a '{other}', and this build reads only '{KIND_STATUS}' approvals"
                ),
            )
        }
        None => return reject(out, "its payload names no kind".into()),
    }
    let payload: Payload = match serde_json::from_str(&file.payload) {
        Ok(p) => p,
        Err(e) => return reject(out, format!("its payload does not parse ({e})")),
    };
    out.path = payload.path.clone();
    out.id = payload.id.clone();
    out.field = payload.field.clone();
    out.from = payload.from.clone();
    out.to = payload.to.clone();
    out.login = payload.login.clone();
    if payload.schema != 1 {
        return reject(out, format!("its schema is {}, not 1", payload.schema));
    }
    let record = Path::new(&payload.path);
    if record.is_absolute()
        || record
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return reject(
            out,
            "it names a path that is not a plain repository path".into(),
        );
    }
    let content = match urzua_io::confine_to_root(root, &root.join(record))
        .ok()
        .and_then(|p| std::fs::read(p).ok())
    {
        Some(c) => c,
        None => {
            return reject(
                out,
                format!("the record it names, {}, is not in the head", payload.path),
            )
        }
    };
    if urzua_io::sha256_hex_of_bytes(&content) != payload.sha256 {
        return reject(
            out,
            format!("the head content of {} is not the content that was signed (it changed after the approval)", payload.path),
        );
    }
    let keys = keys_for(actors, &payload.login);
    if keys.is_empty() {
        return reject(
            out,
            format!(
                "the actors file lists no SSH signing key for '{}'",
                payload.login
            ),
        );
    }
    if let Err(why) = sshsig::verify(
        &payload.login,
        keys,
        sshsig::APPROVAL_NAMESPACE,
        file.payload.as_bytes(),
        &file.signature,
    ) {
        return reject(out, why);
    }
    out
}

/// Every attestation the change adds or modifies, each checked against the
/// head: one committed by an earlier change approved that change's move, not
/// this one's. Read only on a `--base` run with an actors file.
pub(crate) fn read_changed(
    root: &Path,
    changed: &[PathBuf],
    actors: &Actors,
) -> Vec<SessionApproval> {
    let mut names: Vec<String> = changed
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|p| {
            p.strip_prefix(DIR)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|n| !n.contains('/') && n.ends_with(".json"))
        })
        .filter(|p| root.join(p).symlink_metadata().is_ok())
        .collect();
    names.sort();
    names.dedup();
    names
        .iter()
        .enumerate()
        .map(|(i, rel)| {
            if i < MAX_FILES {
                read_one(root, rel, actors)
            } else {
                SessionApproval {
                    file: rel.clone(),
                    rejected: Some(format!(
                        "it was not read: a change is read for at most {MAX_FILES} approvals"
                    )),
                    ..SessionApproval::default()
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_payload_serialises_in_one_canonical_form() {
        let p = Payload {
            date: "2026-12-01".into(),
            field: "Status".into(),
            from: "Proposed".into(),
            id: "ADR-1".into(),
            kind: KIND_STATUS.into(),
            login: "alice".into(),
            nonce: "abc".into(),
            path: "docs/adr/ADR-1-a.md".into(),
            schema: 1,
            sha256: "00".into(),
            to: "Accepted".into(),
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"date":"2026-12-01","field":"Status","from":"Proposed","id":"ADR-1","kind":"status","login":"alice","nonce":"abc","path":"docs/adr/ADR-1-a.md","schema":1,"sha256":"00","to":"Accepted"}"#
        );
        assert!(file_name("ADR-1", "abc").is_some());
        assert!(file_name("../x", "abc").is_none());
    }
}
