//! A revision read in place of the working tree, for `board` and `roadmap`
//! `--ref` (`MILE-415`): the commit is checked out on its own, so the records,
//! the configuration and any file a locator reads all come from it.

use std::path::PathBuf;

use urzua_core::report::{FailingAs, Failure, FailureKind, ReadAt};
use urzua_io::CommitCheckout;

use crate::session::Session;

pub(super) struct AtRef {
    pub(super) read_at: ReadAt,
    checkout: CommitCheckout,
}

/// The full commit id `rev` names now, or an error naming `rev`.
pub(super) fn resolve(rev: &str) -> Result<String, Failure> {
    let repo_root = crate::discovery::find_repo_root(&[]).failing(FailureKind::Environment)?;
    urzua_io::resolve_commit(&repo_root, rev).map_err(|e| Failure::usage(format!("--ref: {e}")))
}

impl AtRef {
    pub(super) fn open(rev: &str, config_path: &Option<PathBuf>) -> Result<AtRef, Failure> {
        if config_path.is_some() {
            return Err(Failure::usage(
                "--ref reads the configuration at the revision, so --config cannot be given with it",
            ));
        }
        let repo_root = crate::discovery::find_repo_root(&[]).failing(FailureKind::Environment)?;
        let commit = resolve(rev)?;
        let checkout =
            CommitCheckout::add(&repo_root, &commit).failing(FailureKind::Environment)?;
        Ok(AtRef {
            read_at: ReadAt {
                rev: rev.to_string(),
                commit,
            },
            checkout,
        })
    }

    fn require_config(&self) -> Result<(), Failure> {
        let config = crate::discovery::default_config_path(self.checkout.path());
        if config.is_file() {
            return Ok(());
        }
        Err(Failure::usage(format!(
            "revision {} has no .urzua/config.yaml",
            self.read_at.rev
        )))
    }

    pub(super) fn session(&self) -> Result<Session, Failure> {
        self.require_config()?;
        Session::open_with(
            &[self.checkout.path().to_path_buf()],
            None,
            |_, _, _| Ok(()),
        )?
        .refusing_escaping_records()
    }
}

/// The session of the working tree, or of the revision when one is given. The
/// checkout is returned with it and must outlive every read of its files.
pub(super) fn open_session(
    rev: Option<&str>,
    config_path: &Option<PathBuf>,
) -> Result<(Session, Option<AtRef>), Failure> {
    match rev {
        Some(rev) => {
            let at = AtRef::open(rev, config_path)?;
            Ok((at.session()?, Some(at)))
        }
        None => Ok((Session::open(config_path.clone())?, None)),
    }
}
