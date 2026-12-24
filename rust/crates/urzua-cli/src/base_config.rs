//! The configuration file as the merge base has it, for every rule that must
//! not take the change's own word for it (`authority.decider_table`, BUG-312).

use std::path::Path;

pub(crate) enum BaseConfig {
    /// The merge base's text.
    At(String),
    /// The configuration is in the repository, and the merge base has no such
    /// file.
    Absent,
    /// The configuration is a file outside the repository, reached through no
    /// link inside it: whoever ran urzua chose it and vouches for it.
    Outside,
    /// The merge base's copy exists and cannot be read, or the repository's own
    /// link leads the configuration outside it.
    Unreadable(String),
}

/// The configuration at `config_path` as `commit` has it. The path as written
/// is asked first and followed through the commit's links, not the checkout's,
/// so a change that turns the file into a link, or points a link elsewhere, is
/// still judged by the file it replaced.
pub(crate) fn read(root: &Path, config_path: &Path, commit: &str) -> BaseConfig {
    let place = crate::repo_path::config_place(root, config_path);
    for name in &place.names {
        match urzua_io::read_at_commit_through_links(root, commit, name) {
            Ok(Some(text)) => return BaseConfig::At(text),
            Ok(None) => {}
            Err(why) => {
                return BaseConfig::Unreadable(format!(
                    "{} could not be read at the merge base ({why})",
                    name.display()
                ))
            }
        }
    }
    match place.leaves_by {
        Some(link) => BaseConfig::Unreadable(format!(
            "the configuration is reached through {}, a symbolic link inside the repository to a file outside it, which the merge base has no copy of",
            link.display()
        )),
        None if place.names.is_empty() => BaseConfig::Outside,
        None => BaseConfig::Absent,
    }
}
