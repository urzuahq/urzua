//! The configuration file as the merge base has it, for every rule that must
//! not take the change's own word for it (`authority.decider_table`, BUG-312).

use std::path::{Path, PathBuf};

use urzua_core::authority::declares_authority;
use urzua_io::GitChanges;

use crate::session::Session;

pub(crate) enum BaseConfig {
    /// The merge base's text of the file the caller named.
    At(String),
    /// The merge base has no such file, and this is another it does have: its
    /// default configuration, or the file the checkout's links lead to. The
    /// change may have made the caller's path miss, so it is judged by this and
    /// by its own table both.
    Instead(String),
    /// The merge base has no such file, no default configuration that declares
    /// `authority`, and nothing where the checkout's links lead.
    Absent,
    /// The configuration is a file outside the repository, reached through no
    /// link inside it: whoever ran urzua named it and vouches for it.
    Outside,
    /// The repository's own links or a submodule lead to a file it does not hold,
    /// and the change leaves every one of them as the merge base has it, so the
    /// file is the same one for both.
    Unchanged,
    /// The merge base has nothing at the path, and a link of the checkout leads
    /// it outside the repository.
    LedOut(Refusal),
    /// The merge base has the file and it cannot be read, or what the caller's
    /// path means is the change's to decide.
    Unreadable(Refusal),
}

pub(crate) struct Refusal {
    pub why: String,
    pub fix: &'static str,
}

pub(crate) const REPAIR: &str = "Repair the configuration on the base branch, or pass --config a copy of the base branch's working configuration kept outside the checkout";
const STAND_ELSEWHERE: &str =
    "Give --config an absolute path, or run urzua at the repository's root";
const NAME_IT_PLAINLY: &str =
    "Give --config a path in which no `..` follows a symbolic link of the repository";

/// The configuration at `config_path` as the merge base has it.
///
/// The caller's own words are asked of the merge base's tree first, its links
/// applied and not the checkout's. Whatever the change did to the checkout can
/// only make those words miss, and a miss is not taken for a base with no
/// configuration while the default one there declares `authority`.
pub(crate) fn read(session: &Session, config_path: &Path, changes: &GitChanges) -> BaseConfig {
    find(session, config_path, changes).unwrap_or_else(BaseConfig::Unreadable)
}

fn find(
    session: &Session,
    config_path: &Path,
    changes: &GitChanges,
) -> Result<BaseConfig, Refusal> {
    let root = &session.repo_root;
    let commit = &changes.merge_base;
    let changed = &changes.unnarrowed().changed;
    let moved = (!config_path.is_absolute()).then(|| {
        crate::repo_path::MovedLinks::new(root, changed, &session.discovered.index_symlinks, |p| {
            urzua_io::directory_at_commit(root, commit, p)
        })
    });
    let stands_elsewhere = |link: &Path, what: &str| {
        Refusal {
        why: format!(
            "the change makes {}, which the merge base has as another directory, a symbolic link {what}, so the relative path {} may not name the file the merge base had there",
            link.display(),
            config_path.display()
        ),
        fix: STAND_ELSEWHERE,
    }
    };
    if let Some(link) = moved.as_ref().and_then(|m| m.to_working_directory()) {
        return Err(stands_elsewhere(
            link,
            "on a way to the directory urzua runs in",
        ));
    }
    let place = crate::repo_path::config_place(root, config_path);
    let at_base = |name: &Path| {
        urzua_io::read_at_commit_through_links(root, commit, name).map_err(|why| Refusal {
            why: format!(
                "{} could not be read at the merge base ({why})",
                name.display()
            ),
            fix: REPAIR,
        })
    };
    let first = |names: &[PathBuf]| -> Result<Option<String>, Refusal> {
        for name in names {
            if let Some(text) = at_base(name)? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    };
    match first(&place.spelled) {
        Ok(Some(text)) => return Ok(BaseConfig::At(text)),
        Ok(None) => {}
        Err(_) if untouched(root, config_path, changed) => return Ok(BaseConfig::Unchanged),
        Err(refusal) => return Err(refusal),
    }
    if let Some(link) = moved.as_ref().and_then(|m| m.any_below_the_root()) {
        return Err(stands_elsewhere(
            link,
            "to somewhere else, and has nothing at the path given",
        ));
    }
    if place.spelled.is_empty() && !place.dots_through_link && place.leaves_by.is_none() {
        return Ok(BaseConfig::Outside);
    }
    let default = at_base(Path::new(".urzua/config.yaml"))?;
    if let Some(text) = default.filter(|t| declares_authority(t)) {
        return Ok(BaseConfig::Instead(text));
    }
    if let Some(text) = first(&place.names)? {
        return Ok(BaseConfig::Instead(text));
    }
    if place.dots_through_link {
        return Err(Refusal {
            why: format!(
                "a symbolic link inside the repository decides what {} means, and the merge base has no such file",
                config_path.display()
            ),
            fix: NAME_IT_PLAINLY,
        });
    }
    let Some(link) = &place.leaves_by else {
        return Ok(BaseConfig::Absent);
    };
    let refusal = Refusal {
        why: format!(
            "the configuration is reached through {}, a symbolic link inside the repository to a file outside it, which the merge base has no copy of",
            link.display()
        ),
        fix: REPAIR,
    };
    if place.spelled.is_empty() {
        return Err(refusal);
    }
    Ok(BaseConfig::LedOut(refusal))
}

/// Whether the change leaves everything the kernel passes on the way to `path`
/// as the merge base has it: no link, submodule pointer or file there is in
/// `changed`, and no link stands where the merge base had files.
fn untouched(root: &Path, path: &Path, changed: &std::collections::HashSet<PathBuf>) -> bool {
    crate::repo_path::trail(root, path).is_some_and(|trail| {
        !trail.iter().any(|step| {
            changed.contains(&step.at)
                || (step.link && changed.iter().any(|c| c.starts_with(&step.at)))
        })
    })
}
