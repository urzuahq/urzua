//! The checks of proposed content one verdict was made from, kept so that
//! `urzua judge` lists the findings of a check that ran instead of running it
//! again (`MILE-445`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use urzua_core::report::{CheckReport, Failure};

/// Everything a check of proposed content is asked: the directory it runs in
/// (which finds the repository and a relative `--config`), the configuration
/// named, the record's repository-relative path and the text. The rest of what
/// it reads is on disk, where nothing is written between two checks of a call.
#[derive(PartialEq, Eq)]
pub(super) struct Proposal {
    cwd: PathBuf,
    config: Option<PathBuf>,
    rel: PathBuf,
    content: String,
}

impl Proposal {
    /// `None` when the check could not be told apart from another: then it is
    /// never reused.
    pub(super) fn at(
        repo_root: &Path,
        config: Option<PathBuf>,
        path: &Path,
        content: &str,
    ) -> Option<Self> {
        Some(Proposal {
            cwd: std::env::current_dir().ok()?,
            config,
            rel: crate::discovery::relative_to_root(repo_root, path).ok()?,
            content: content.to_string(),
        })
    }
}

type Outcome = Result<Rc<CheckReport>, Failure>;

#[derive(Clone, Default)]
pub(super) struct ProposalChecks(Rc<RefCell<Vec<(Proposal, Outcome)>>>);

impl ProposalChecks {
    pub(super) fn keep(&self, asked: Proposal, outcome: Outcome) {
        self.0.borrow_mut().push((asked, outcome));
    }

    /// What the check of exactly this proposal gave, when the verdict ran it.
    pub(super) fn of(&self, asked: &Proposal) -> Option<Outcome> {
        let kept = self.0.borrow();
        kept.iter()
            .find(|(a, _)| a == asked)
            .map(|(_, outcome)| outcome.clone())
    }
}
