//! Where `board` and `roadmap` write their page.

use std::path::{Path, PathBuf};

use urzua_core::report::{FailingAs, Failure, FailureKind};

use crate::checked_write::{Target, Writer};
use crate::discovery::{find_repo_root, load_config};
use crate::session::Workspace;

/// A page's file as the report names it, judged and ready to be written.
pub(super) struct PageFile {
    pub(super) path: PathBuf,
    target: Target,
}

impl PageFile {
    /// `out`, relative to the working directory, or else `default` in urzua's
    /// own folder. The gates of every repository the page is drawn from are met:
    /// the current one and each of `repos`.
    pub(super) fn at(
        config_path: &Option<PathBuf>,
        repos: &[PathBuf],
        out: Option<PathBuf>,
        default: &str,
    ) -> Result<PageFile, Failure> {
        let Some(path) = out else {
            let ws = Workspace::open(&[], config_path.clone())?;
            let target = Writer::unattested(&ws.repo_root, ws.config.authority.as_ref())
                .check_own(Path::new(default))
                .failing(FailureKind::Environment)?;
            let path = ws.repo_root.join(default);
            return Ok(PageFile { path, target });
        };
        let running = config_path.as_ref().map(load_config).transpose()?;
        let gates = running.as_ref().and_then(|c| c.authority.as_ref());
        for repo in repos {
            let root =
                find_repo_root(std::slice::from_ref(repo)).failing(FailureKind::Environment)?;
            Writer::unattested(&root, None)
                .check_named(&path)
                .failing(FailureKind::Environment)?;
        }
        let root = find_repo_root(&[]).failing(FailureKind::Environment)?;
        let target = Writer::unattested(&root, gates)
            .check_named(&path)
            .failing(FailureKind::Environment)?;
        Ok(PageFile { path, target })
    }

    pub(super) fn write(&self, page: &str) -> Result<(), Failure> {
        self.target
            .replace(page)
            .map_err(|e| format!("could not write {}: {e}", self.path.display()))
            .failing(FailureKind::Environment)
    }
}
