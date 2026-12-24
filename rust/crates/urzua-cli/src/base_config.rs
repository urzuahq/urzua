//! The configuration file as the merge base has it, for every rule that must
//! not take the change's own word for it (`authority.decider_table`, BUG-312).

use std::path::{Path, PathBuf};

use urzua_core::authority::declares_authority;
use urzua_io::GitChanges;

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
    /// The merge base has nothing at the path, and a link of the checkout leads
    /// it outside the repository.
    LedOut(String),
    /// The merge base has the file and it cannot be read, or what the caller's
    /// path means is the change's to decide.
    Unreadable(String),
}

/// The configuration at `config_path` as the merge base has it.
///
/// The caller's own words are asked of the merge base's tree first, its links
/// applied and not the checkout's. Whatever the change did to the checkout can
/// only make those words miss, and a miss is not taken for a base with no
/// configuration while the default one there declares `authority`.
pub(crate) fn read(root: &Path, config_path: &Path, changes: &GitChanges) -> BaseConfig {
    if !config_path.is_absolute() {
        let changed = &changes.unnarrowed().changed;
        if let Some(link) = crate::repo_path::link_to_working_directory(root, changed) {
            return BaseConfig::Unreadable(format!(
                "the change makes {} a symbolic link to the directory urzua runs in or to one above it, so the relative path {} may not name the file the merge base had there; run from another directory or give an absolute path",
                link.display(),
                config_path.display()
            ));
        }
    }
    let place = crate::repo_path::config_place(root, config_path);
    let at_base = |name: &Path| {
        urzua_io::read_at_commit_through_links(root, &changes.merge_base, name).map_err(|why| {
            BaseConfig::Unreadable(format!(
                "{} could not be read at the merge base ({why})",
                name.display()
            ))
        })
    };
    let first = |names: &[PathBuf]| -> Result<Option<String>, BaseConfig> {
        for name in names {
            if let Some(text) = at_base(name)? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    };
    let found = || -> Result<BaseConfig, BaseConfig> {
        if let Some(text) = first(&place.spelled)? {
            return Ok(BaseConfig::At(text));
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
        Ok(match (place.dots_through_link, &place.leaves_by) {
            (true, _) => BaseConfig::Unreadable(format!(
                "a symbolic link inside the repository decides what {} means, and the merge base has no such file",
                config_path.display()
            )),
            (false, Some(link)) => {
                let why = format!(
                    "the configuration is reached through {}, a symbolic link inside the repository to a file outside it, which the merge base has no copy of",
                    link.display()
                );
                if place.spelled.is_empty() {
                    BaseConfig::Unreadable(why)
                } else {
                    BaseConfig::LedOut(why)
                }
            }
            (false, None) => BaseConfig::Absent,
        })
    };
    found().unwrap_or_else(|unreadable| unreadable)
}
