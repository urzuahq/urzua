//! The configuration file as the merge base has it, for every rule that must
//! not take the change's own word for it (`authority.decider_table`, BUG-312).

use std::path::Path;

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
    Instead {
        text: String,
        /// `text` is what the merge base's own tree holds, and not a file
        /// outside it that its links lead to.
        committed: bool,
    },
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
const STAND_ELSEWHERE: &str = "Give --config an absolute path, written out from the repository's root and not from the working directory, and run urzua at that root";
const MAKE_READABLE: &str = "Make the file it leads to readable where urzua runs, or pass --config a copy of the base branch's working configuration kept outside the checkout";
const NOT_THERE: &str = "Name the new file by its own path instead of the link's, or pass --config a copy of the base branch's working configuration kept outside the checkout";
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
        crate::repo_path::MovedPlaces::new(root, changed, &session.discovered.index_symlinks, |p| {
            urzua_io::directory_at_commit(root, commit, p)
        })
    });
    let stands_elsewhere = |at: &Path, what: &str| {
        let why = format!(
            "at the merge base {} led to a directory, the change makes it lead elsewhere, and {what}, so the relative path {} may not name the file the merge base had there",
            at.display(),
            config_path.display()
        );
        Refusal {
            why,
            fix: STAND_ELSEWHERE,
        }
    };
    if let Some(at) = moved.as_ref().and_then(|m| m.to_working_directory()) {
        return Err(stands_elsewhere(
            at,
            "the directory urzua runs in can be reached through it",
        ));
    }
    let place = crate::repo_path::config_place(root, config_path);
    let at_base = |name: &Path| {
        urzua_io::read_at_commit_through_links(root, commit, name)
            .map_err(|why| not_read(root, commit, name, why))
    };
    // A file the change cannot have written is read where it is, and one that
    // cannot be read there is not one that is not there.
    let of_the_base = |name: &Path| match at_base(name) {
        Err(_) if untouched(root, &root.join(name), changes) => {
            read_where_it_is(root, name).map(|text| Some((text, false)))
        }
        read => read.map(|text| text.map(|text| (text, true))),
    };
    for name in &place.spelled {
        match at_base(name) {
            Ok(Some(text)) => return Ok(BaseConfig::At(text)),
            Ok(None) => {}
            Err(_) if untouched(root, config_path, changes) => return Ok(BaseConfig::Unchanged),
            Err(refusal) => return Err(refusal),
        }
    }
    if place.spelled.is_empty() && !place.dots_through_link && place.leaves_by.is_none() {
        return Ok(BaseConfig::Outside);
    }
    if let Some(at) = moved.as_ref().and_then(|m| m.on_the_way_to(config_path)) {
        return Err(stands_elsewhere(
            at,
            "the merge base has nothing at the path given",
        ));
    }
    let default = of_the_base(Path::new(".urzua/config.yaml"))?;
    if let Some((text, committed)) = default.filter(|(t, _)| declares_authority(t)) {
        return Ok(BaseConfig::Instead { text, committed });
    }
    for name in &place.names {
        if let Some((text, committed)) = of_the_base(name)? {
            return Ok(BaseConfig::Instead { text, committed });
        }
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

/// Whether `commit` holds the `authority` table this run read, at the path the
/// caller gave with links applied as the commit has them. Where the checkout's
/// links lead is not asked: an uncommitted link can lead to another file the
/// commit holds. An edit elsewhere in the file leaves the table the commit's own.
pub(crate) fn holds_the_table(session: &Session, commit: &str) -> bool {
    let root = &session.repo_root;
    let place = crate::repo_path::config_place(root, &session.config_path);
    session.config.authority.is_some()
        && place
            .spelled
            .first()
            .and_then(|name| urzua_io::read_at_commit_through_links(root, commit, name).ok()?)
            .and_then(|text| urzua_core::config::parse(&text).ok())
            .is_some_and(|held| held.authority == session.config.authority)
}

fn read_where_it_is(root: &Path, name: &Path) -> Result<String, Refusal> {
    std::fs::read_to_string(root.join(name)).map_err(|e| Refusal {
        why: format!(
            "{}, which the merge base only links to, could not be read ({e})",
            name.display()
        ),
        fix: MAKE_READABLE,
    })
}

fn not_read(root: &Path, commit: &str, name: &Path, why: urzua_io::NotRead) -> Refusal {
    let shown = name.display();
    let because = |why: &str| Refusal {
        why: format!("{shown} could not be read at the merge base ({why})"),
        fix: REPAIR,
    };
    match why {
        urzua_io::NotRead::Because(why) => because(&why),
        urzua_io::NotRead::LinkToNothing => {
            let in_a_submodule = crate::repo_path::trail(root, &root.join(name))
                .into_iter()
                .flatten()
                .any(|step| urzua_io::submodule_at_commit(root, commit, &step.at));
            if in_a_submodule {
                return because("a symbolic link there leads into a submodule");
            }
            Refusal {
                why: format!(
                    "the merge base has a symbolic link on the way to {shown} and no file where it leads, so it has no such configuration"
                ),
                fix: NOT_THERE,
            }
        }
    }
}

/// Whether the change leaves everything the kernel passes on the way to `path`
/// as the merge base has it: each file, link and submodule pointer there has the
/// same mode and object id in both commits' trees, none was edited since, and no
/// link stands where the merge base had files.
fn untouched(root: &Path, path: &Path, changes: &GitChanges) -> bool {
    let Some(trail) = crate::repo_path::trail(root, path) else {
        return false;
    };
    let changed = &changes.unnarrowed().changed;
    if trail.iter().any(|step| {
        changed.contains(&step.at) || (step.link && changed.iter().any(|c| c.starts_with(&step.at)))
    }) {
        return false;
    }
    let passed: Vec<&Path> = trail
        .iter()
        .map(|step| step.at.as_path())
        .filter(|at| !at.as_os_str().is_empty())
        .collect();
    let at = |commit| urzua_io::entries_at_commit(root, commit, &passed);
    match (at(&changes.merge_base), at("HEAD")) {
        (Ok(then), Ok(now)) => then == now,
        _ => false,
    }
}
