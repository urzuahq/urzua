//! Where a path lands in the repository, whatever spelling names it (BUG-312).
//!
//! The repository root is canonical, and a path a caller names need not be: it
//! may reach the repository through a symlinked parent or temporary directory.
//! Comparing the two as text then says "outside the repository" of a file that
//! is in it. [`enter`] follows links until the path is in the repository and
//! keeps the rest as written, because a link inside the repository is judged as
//! itself (`identity.record-symlink-escapes`, the path gates); a caller that
//! needs the file at the end of the links asks for that too
//! ([`config_place`], [`follow`]).

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// As many links as a kernel follows before it calls the path a loop.
const HOPS: usize = 40;

/// One step of walking a path.
#[derive(Clone)]
enum Step {
    /// A root (`/`, or a drive prefix and root): start again from it.
    Reset(PathBuf),
    Parent,
    Name(OsString),
}

fn steps(path: &Path) -> Vec<Step> {
    let mut head = PathBuf::new();
    let mut rest = Vec::new();
    for c in path.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => head.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => rest.push(Step::Parent),
            Component::Normal(n) => rest.push(Step::Name(n.to_owned())),
        }
    }
    if !head.as_os_str().is_empty() {
        rest.insert(0, Step::Reset(head));
    }
    rest
}

/// A path walked one step at a time as the kernel walks it. `at` holds no link.
struct Walk {
    queue: VecDeque<Step>,
    at: PathBuf,
    hops_left: usize,
}

enum Moved {
    On,
    /// The link at this path was followed.
    Through(PathBuf),
    End,
    /// Too many links, or one that cannot be read.
    Lost,
}

impl Walk {
    fn new(abs: &Path, hops: usize) -> Walk {
        Walk {
            queue: steps(abs).into(),
            at: PathBuf::new(),
            hops_left: hops,
        }
    }

    fn step(&mut self) -> Moved {
        match self.queue.pop_front() {
            None => return Moved::End,
            Some(Step::Reset(root)) => self.at = root,
            Some(Step::Parent) => {
                self.at.pop();
            }
            Some(Step::Name(name)) => {
                let next = self.at.join(&name);
                if !is_link(&next) {
                    self.at = next;
                    return Moved::On;
                }
                let Ok(target) = std::fs::read_link(&next) else {
                    return Moved::Lost;
                };
                if self.hops_left == 0 {
                    return Moved::Lost;
                }
                self.hops_left -= 1;
                for step in steps(&target).into_iter().rev() {
                    self.queue.push_front(step);
                }
                return Moved::Through(next);
            }
        }
        Moved::On
    }
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// `abs` with every symbolic link followed, including a link whose target does
/// not exist yet: a write through it creates the target, so the target is the
/// file written. `canonicalize` cannot do that, because it fails on a dangling
/// link and the fallback of resolving the parent only then keeps the link's own
/// name. `None` after more than `hops` links (a loop).
pub(crate) fn follow(abs: &Path, hops: usize) -> Option<PathBuf> {
    let mut walk = Walk::new(abs, hops);
    loop {
        match walk.step() {
            Moved::On | Moved::Through(_) => {}
            Moved::End => return Some(walk.at),
            Moved::Lost => return None,
        }
    }
}

/// The repository root, recognised by what directory it is and not only by its
/// text: a case-insensitive file system and a bind mount give one directory
/// several spellings none of which is a link.
struct Root {
    path: PathBuf,
    id: Option<DirId>,
}

type DirId = (u64, u64);

#[cfg(unix)]
fn dir_id(path: &Path) -> Option<DirId> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn dir_id(_: &Path) -> Option<DirId> {
    None
}

impl Root {
    fn new(root: &Path) -> Root {
        let path = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let id = dir_id(&path);
        Root { path, id }
    }

    fn is(&self, dir: &Path) -> bool {
        dir == self.path || (self.id.is_some() && dir_id(dir) == self.id)
    }

    fn holds(&self, path: &Path) -> bool {
        path.starts_with(&self.path) || path.ancestors().any(|a| self.is(a))
    }

    /// The steps left once a walk stands at the root, as a path below it with
    /// links kept as written. `None` when they lead out of the repository.
    fn below(&self, left: &VecDeque<Step>) -> Option<PathBuf> {
        let mut rel = PathBuf::new();
        for step in left {
            match step {
                Step::Name(name) => rel.push(name),
                Step::Parent if rel.as_os_str().is_empty() => return None,
                Step::Parent => {
                    let here = self.path.join(&rel);
                    if is_link(&here) {
                        let real = here.canonicalize().ok()?;
                        rel = real.parent()?.strip_prefix(&self.path).ok()?.to_path_buf();
                    } else {
                        rel.pop();
                    }
                }
                Step::Reset(_) => return None,
            }
        }
        Some(rel)
    }

    fn enter(&self, abs: &Path) -> Option<PathBuf> {
        let mut walk = Walk::new(abs, HOPS);
        loop {
            if self.is(&walk.at) {
                if let Some(rel) = self.below(&walk.queue) {
                    return Some(rel);
                }
            }
            match walk.step() {
                Moved::On | Moved::Through(_) => {}
                Moved::End | Moved::Lost => return None,
            }
        }
    }

    /// The first link inside the repository that `abs` is reached through.
    fn first_link(&self, abs: &Path) -> Option<PathBuf> {
        let mut walk = Walk::new(abs, HOPS);
        loop {
            match walk.step() {
                Moved::On => {}
                Moved::Through(link) if self.holds(link.parent()?) => {
                    return Some(self.enter(&link).unwrap_or(link))
                }
                Moved::Through(_) => {}
                Moved::End | Moved::Lost => return None,
            }
        }
    }
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .and_then(|c| c.canonicalize())
        .unwrap_or_default()
        .join(path)
}

/// `path` (absolute, or relative to the working directory) as the repository
/// names it, or `None` when it is not in the repository. It need not exist.
pub(crate) fn enter(root: &Path, path: &Path) -> Option<PathBuf> {
    let abs = absolute(path);
    if !abs.components().any(|c| c == Component::ParentDir) {
        if let Ok(rel) = abs.strip_prefix(root) {
            return Some(rel.components().collect());
        }
    }
    Root::new(root).enter(&abs)
}

/// An absolute `path` as a report names it: repository-relative where the file
/// is in the repository. A relative one is kept as the caller wrote it.
pub(crate) fn shown(root: &Path, path: &Path) -> PathBuf {
    if !path.is_absolute() {
        return path.to_path_buf();
    }
    enter(root, path).unwrap_or_else(|| path.to_path_buf())
}

/// Where a configuration file is, seen from the repository.
pub(crate) struct ConfigPlace {
    /// Its repository-relative names: as the caller's path enters the
    /// repository, then as every link resolves, once each. Empty when it has
    /// none.
    pub names: Vec<PathBuf>,
    /// The link inside the repository that leads to a file outside it: such a
    /// file is the change's choice, although it is not in the repository.
    pub leaves_by: Option<PathBuf>,
}

pub(crate) fn config_place(root: &Path, path: &Path) -> ConfigPlace {
    let abs = absolute(path);
    let mut names: Vec<PathBuf> = enter(root, &abs).into_iter().collect();
    let inside = abs.canonicalize().ok().and_then(|r| enter(root, &r));
    let leaves_by = match inside {
        Some(_) => None,
        None => Root::new(root).first_link(&abs),
    };
    names.extend(inside.filter(|r| names.first() != Some(r)));
    ConfigPlace { names, leaves_by }
}

/// The repository-relative names of the configuration file ([`ConfigPlace`]).
pub(crate) fn config_names(root: &Path, path: &Path) -> Vec<PathBuf> {
    config_place(root, path).names
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Dir(PathBuf);

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `real/repo` with `docs/a.md` and a link `inner -> docs`, `link -> real`,
    /// and `out -> real/repo/docs`.
    fn laid(name: &str) -> Dir {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("urzua-repo-path-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("real/repo/docs/deep")).unwrap();
        std::fs::write(dir.join("real/repo/docs/a.md"), "a").unwrap();
        std::fs::write(dir.join("x.yaml"), "a").unwrap();
        symlink(dir.join("real"), dir.join("link")).unwrap();
        symlink("docs/deep", dir.join("real/repo/inner")).unwrap();
        symlink("real/repo/docs", dir.join("out")).unwrap();
        symlink("../../x.yaml", dir.join("real/repo/leaves.yaml")).unwrap();
        symlink("loop", dir.join("loop")).unwrap();
        Dir(dir)
    }

    #[test]
    fn enter_names_a_path_from_the_root_and_keeps_links_inside_as_written() {
        let d = laid("enter");
        let root = d.0.join("real/repo");
        for (path, want) in [
            ("real/repo", Some("")),
            ("real/repo/docs/a.md", Some("docs/a.md")),
            ("link/repo/docs/a.md", Some("docs/a.md")),
            ("link/repo/new/not-yet.md", Some("new/not-yet.md")),
            ("out/a.md", Some("docs/a.md")),
            ("out/not-yet.md", Some("docs/not-yet.md")),
            ("link/repo/inner/x.md", Some("inner/x.md")),
            ("link/repo/inner/../a.md", Some("docs/a.md")),
            ("real/repo/docs/../docs/./a.md", Some("docs/a.md")),
            ("real/repo/../repo/docs/a.md", Some("docs/a.md")),
            ("real/repo/../../x.yaml", None),
            ("real/repo-two/a.md", None),
            ("x.yaml", None),
            ("loop/a.md", None),
        ] {
            assert_eq!(
                enter(&root, &d.0.join(path)),
                want.map(PathBuf::from),
                "{path}"
            );
            assert_eq!(
                enter(&d.0.join("link/repo"), &d.0.join(path)),
                want.map(PathBuf::from),
                "{path} from the linked root"
            );
        }
    }

    #[test]
    fn a_configuration_place_says_which_link_of_the_repository_leads_out() {
        let d = laid("place");
        let root = d.0.join("real/repo");
        let place = |p: &str| {
            let place = config_place(&root, &d.0.join(p));
            (place.names, place.leaves_by)
        };
        let names = |n: &[&str]| n.iter().map(PathBuf::from).collect::<Vec<_>>();
        std::fs::write(root.join("docs/deep/c.yaml"), "a").unwrap();
        assert_eq!(
            place("link/repo/inner/c.yaml"),
            (names(&["inner/c.yaml", "docs/deep/c.yaml"]), None)
        );
        assert_eq!(place("x.yaml"), (names(&[]), None));
        assert_eq!(
            place("link/repo/leaves.yaml"),
            (names(&["leaves.yaml"]), Some(PathBuf::from("leaves.yaml")))
        );
        symlink("link/repo/leaves.yaml", d.0.join("to-leaves")).unwrap();
        assert_eq!(place("to-leaves").1, Some(PathBuf::from("leaves.yaml")));
    }
}
