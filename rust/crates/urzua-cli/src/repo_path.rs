//! Where a path lands in the repository, whatever spelling names it (BUG-312).
//!
//! The repository root is canonical, and a path a caller names need not be: it
//! may reach the repository through a symlinked parent or temporary directory.
//! Comparing the two as text then says "outside the repository" of a file that
//! is in it.
//!
//! One path can have several names in the repository, and none stands for the
//! others. [`lexical`] takes `..` off the text, so no link in the checkout can
//! change what it says. [`enter`] walks as the kernel does, `..` after a link
//! included, and keeps the links after that as written, because a link inside
//! the repository is judged as itself (`identity.record-symlink-escapes`, the
//! path gates). [`follow`] goes to the end of every link. A guard that refuses
//! a path asks about all of them; whoever wrote the checkout chose what the last
//! two say.

use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// As many links as a kernel follows before it calls the path a loop.
pub(crate) const HOPS: usize = 40;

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

pub(crate) fn is_link(path: &Path) -> bool {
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

/// The folders a write to `path` goes by: that of its text, of each link that is
/// followed and of the file it ends at.
pub(crate) fn folders_on_the_way(path: &Path) -> Vec<PathBuf> {
    let abs = absolute(path);
    let mut out: Vec<PathBuf> = Vec::new();
    let mut note = |at: &Path| {
        let folder = at.parent().map(Path::to_path_buf);
        out.extend(folder.filter(|f| !out.contains(f)));
    };
    if let Some(text) = without_dots(&abs) {
        note(&text);
    }
    let mut walk = Walk::new(&abs, HOPS);
    loop {
        match walk.step() {
            Moved::On => {}
            Moved::Through(link) => note(&link),
            Moved::End => {
                note(&walk.at);
                return out;
            }
            Moved::Lost => return out,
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

    /// `abs` below the root with every `..` kept, as far as no link of the
    /// repository has been followed: the caller's own words, for a tree other
    /// than the checkout to give a meaning to.
    fn spelled(&self, abs: &Path) -> Option<PathBuf> {
        let mut walk = Walk::new(abs, HOPS);
        loop {
            if self.is(&walk.at) {
                let left = walk.queue.iter().map(|step| match step {
                    Step::Name(name) => Component::Normal(name),
                    Step::Parent | Step::Reset(_) => Component::ParentDir,
                });
                let raw: PathBuf = left.collect();
                if without_dots(&raw).is_some() {
                    return Some(raw);
                }
            }
            match walk.step() {
                Moved::On => {}
                Moved::Through(link) if !self.holds(link.parent()?) => {}
                Moved::Through(_) | Moved::End | Moved::Lost => return None,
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

/// `path` with each `..` taking off the name before it, or `None` when one has
/// nothing left to take off.
fn without_dots(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            Component::ParentDir if out.has_root() => {}
            Component::ParentDir => return None,
            other => out.push(other),
        }
    }
    Some(out)
}

pub(crate) fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .and_then(|c| c.canonicalize())
        .unwrap_or_default()
        .join(path)
}

/// `path` (absolute, or relative to the working directory) as the repository
/// names it once `..` is taken off its text, or `None` when that is outside.
/// Links on the way to the repository are followed; it need not exist.
pub(crate) fn lexical(root: &Path, path: &Path) -> Option<PathBuf> {
    textual(root, path).or_else(|| {
        Root::new(root)
            .spelled(&absolute(path))
            .and_then(|raw| without_dots(&raw))
    })
}

/// [`lexical`] with no link followed at all: `None` for a path that reaches the
/// repository only through one.
pub(crate) fn textual(root: &Path, path: &Path) -> Option<PathBuf> {
    let plain = without_dots(&absolute(path))?;
    plain.strip_prefix(root).ok().map(Path::to_path_buf)
}

/// The one name to use for `path`: its text, or, where that says nothing of the
/// repository, the place the kernel walks to. A text that says one thing while
/// the walk ends elsewhere is not believed on the strength of a link.
pub(crate) fn name(root: &Path, path: &Path) -> Option<PathBuf> {
    textual(root, path).or_else(|| enter(root, path))
}

/// `path` as the repository names it when it is walked as the kernel walks it,
/// or `None` when it does not lead into the repository. It need not exist.
pub(crate) fn enter(root: &Path, path: &Path) -> Option<PathBuf> {
    let abs = absolute(path);
    if !abs.components().any(|c| c == Component::ParentDir) {
        if let Ok(rel) = abs.strip_prefix(root) {
            return Some(rel.components().collect());
        }
    }
    Root::new(root).enter(&abs)
}

/// Every name `path` has in the repository before its last links are followed:
/// [`lexical`], then [`enter`], once each.
pub(crate) fn names(root: &Path, path: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = lexical(root, path).into_iter().collect();
    out.extend(enter(root, path).filter(|e| out.first() != Some(e)));
    out
}

/// The file a write to `path` changes, every link followed, as the repository
/// names it, whether it exists yet or not. `None` when it cannot be resolved
/// within `hops` links or is outside the repository.
pub(crate) fn resolved(root: &Path, path: &Path, hops: usize) -> Option<PathBuf> {
    enter(root, &follow(&absolute(path), hops)?)
}

/// Every name a write to `path` has in the repository, once each: [`names`], then
/// [`resolved`]. A gate that covers any of them covers the write: the text is
/// what the caller claims, and the last two are what is written.
pub(crate) fn written_names(root: &Path, path: &Path, hops: usize) -> Vec<PathBuf> {
    let mut out = names(root, path);
    out.extend(resolved(root, path, hops).filter(|r| !out.contains(r)));
    out
}

/// Where `path` leads when that is the caller's own file outside the repository:
/// no link of the repository is on the way, so no checkout chose the place.
pub(crate) fn callers_own(root: &Path, path: &Path) -> Option<PathBuf> {
    let abs = absolute(path);
    if is_link(&abs) && !abs.exists() {
        return None;
    }
    let repo = Root::new(root);
    let end = follow(&abs, HOPS)?;
    (!repo.holds(&end) && repo.first_link(&abs).is_none()).then_some(end)
}

/// An absolute `path` as a report names it: repository-relative where the file
/// is in the repository. A relative one is kept as the caller wrote it.
pub(crate) fn shown(root: &Path, path: &Path) -> PathBuf {
    if !path.is_absolute() {
        return path.to_path_buf();
    }
    name(root, path).unwrap_or_else(|| path.to_path_buf())
}

/// Where a configuration file is, seen from the repository.
pub(crate) struct ConfigPlace {
    /// What the caller wrote, below the root, that no link of the checkout has
    /// a say in: with `..` kept, for the merge base's own links to be applied
    /// to, then with `..` taken off the text.
    pub spelled: Vec<PathBuf>,
    /// Its names in the checkout: with `..` taken off the text, as the kernel
    /// walks it, and as every link resolves, once each.
    pub names: Vec<PathBuf>,
    /// A link of the checkout decides what the caller's `..` means.
    pub dots_through_link: bool,
    /// The link inside the repository that leads to a file outside it.
    pub leaves_by: Option<PathBuf>,
}

pub(crate) fn config_place(root: &Path, path: &Path) -> ConfigPlace {
    let abs = absolute(path);
    let repo = Root::new(root);
    let (plain, entered) = (lexical(root, &abs), enter(root, &abs));
    let inside = abs.canonicalize().ok().and_then(|r| enter(root, &r));
    let leaves_by = match inside {
        Some(_) => None,
        None => repo.first_link(&abs),
    };
    let once = |all: Vec<Option<PathBuf>>| {
        let mut out: Vec<PathBuf> = Vec::new();
        for name in all.into_iter().flatten() {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    };
    ConfigPlace {
        dots_through_link: plain != entered,
        spelled: once(vec![repo.spelled(&abs), plain.clone()]),
        names: once(vec![plain, entered, inside]),
        leaves_by,
    }
}

/// The repository-relative names of the configuration file ([`ConfigPlace`]).
pub(crate) fn config_names(root: &Path, path: &Path) -> Vec<PathBuf> {
    config_place(root, path).names
}

/// One place in the repository that the kernel passes on the way to a path.
pub(crate) struct Passed {
    pub at: PathBuf,
    pub link: bool,
}

/// Everything in the repository that is passed on the way to `path`, links
/// followed as they are met. `None` when the walk does not end, or passes a
/// place in the repository that has no name below the root.
pub(crate) fn trail(root: &Path, path: &Path) -> Option<Vec<Passed>> {
    let repo = Root::new(root);
    let mut walk = Walk::new(&absolute(path), HOPS);
    let mut out = Vec::new();
    loop {
        let (at, link) = match walk.step() {
            Moved::On => (walk.at.clone(), false),
            Moved::Through(link) => (link, true),
            Moved::End => return Some(out),
            Moved::Lost => return None,
        };
        let below = if link { at.parent()? } else { &at };
        if repo.holds(below) {
            let at = at.strip_prefix(&repo.path).ok()?.to_path_buf();
            out.push(Passed { at, link });
        }
    }
}

/// The places a change makes lead elsewhere: where the merge base had a
/// directory, or a link or a submodule that led to one, and the change puts a
/// link, or another directory or submodule pointer. Somebody can have entered the
/// working directory through one and stand somewhere else than the merge base
/// would have put them. A path that led to no directory at the merge base is not
/// one: nobody can have been told to use it.
pub(crate) struct MovedPlaces {
    root: PathBuf,
    here: PathBuf,
    places: Vec<PathBuf>,
    links: Vec<PathBuf>,
    /// The links at a path that led to no directory at the merge base.
    added: HashSet<PathBuf>,
}

/// A link: the directory it stands in and where it ends.
struct Lead<'a> {
    link: &'a PathBuf,
    from: PathBuf,
    to: PathBuf,
}

impl MovedPlaces {
    pub(crate) fn new(
        root: &Path,
        changed: &HashSet<PathBuf>,
        tracked: &HashSet<PathBuf>,
        directory_at_base: impl Fn(&Path) -> bool,
    ) -> MovedPlaces {
        // A directory replaced by a link that is not yet committed shows only as
        // its files deleted, so what is above a changed path is looked at too.
        let mut places: Vec<PathBuf> = changed
            .iter()
            .flat_map(|rel| rel.ancestors())
            .filter(|rel| !rel.as_os_str().is_empty())
            .collect::<HashSet<_>>()
            .into_iter()
            .filter(|rel| {
                let at = root.join(rel);
                is_link(&at) || (changed.contains(*rel) && at.is_dir())
            })
            .filter(|rel| directory_at_base(rel))
            .map(Path::to_path_buf)
            .collect();
        places.sort();
        let links: Vec<PathBuf> = places
            .iter()
            .chain(tracked)
            .filter(|rel| is_link(&root.join(rel)))
            .cloned()
            .collect();
        let added = links
            .iter()
            .filter(|link| changed.contains(*link) && !places.contains(link))
            .cloned()
            .collect();
        MovedPlaces {
            root: root.to_path_buf(),
            here: absolute(Path::new("")),
            places,
            links,
            added,
        }
    }

    /// A moved place the working directory can be reached through.
    pub(crate) fn to_working_directory(&self) -> Option<&Path> {
        if self.places.is_empty() {
            return None;
        }
        let above = |dir: &Path| -> Vec<PathBuf> {
            dir.ancestors()
                .take_while(|a| a.starts_with(&self.root))
                .map(Path::to_path_buf)
                .collect()
        };
        let leads: Vec<Lead> = self
            .links
            .iter()
            .filter_map(|link| {
                let at = self.root.join(link);
                Some(Lead {
                    link,
                    from: at.parent()?.canonicalize().ok()?,
                    to: at.canonicalize().ok()?,
                })
            })
            .collect();
        let mut on_the_way: HashSet<PathBuf> = above(&self.here).into_iter().collect();
        let mut holds_a_link: HashSet<PathBuf> = HashSet::new();
        loop {
            let before = holds_a_link.len();
            for lead in leads.iter().filter(|l| on_the_way.contains(&l.to)) {
                holds_a_link.extend(above(&lead.from));
            }
            on_the_way.extend(holds_a_link.iter().cloned());
            if holds_a_link.len() == before {
                break;
            }
        }
        // A link can pass a moved place and leave it by a `..`, which only its
        // steps show, not its end.
        let passes = |lead: &Lead| self.on_the_way_to(&self.root.join(lead.link));
        leads
            .iter()
            .filter(|lead| on_the_way.contains(&lead.to) && !self.added.contains(lead.link))
            .find_map(passes)
            .or_else(|| {
                self.places
                    .iter()
                    .find(|place| holds_a_link.contains(&self.root.join(place)))
                    .map(PathBuf::as_path)
            })
    }

    /// A moved place that is passed on the way to `path`; any of them when the
    /// way cannot be walked, since then none can be ruled out.
    pub(crate) fn on_the_way_to(&self, path: &Path) -> Option<&Path> {
        let steps = trail(&self.root, path);
        self.places
            .iter()
            .find(|place| match &steps {
                Some(steps) => steps.iter().any(|step| step.at == **place),
                None => true,
            })
            .map(PathBuf::as_path)
    }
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
    fn the_text_of_a_path_keeps_its_name_whatever_a_link_makes_of_its_dots() {
        let d = laid("text");
        let root = d.0.join("real/repo");
        for (path, text, walked) in [
            ("real/repo/inner/../a.md", Some("a.md"), Some("docs/a.md")),
            ("link/repo/inner/../a.md", Some("a.md"), Some("docs/a.md")),
            ("real/repo/inner/../../x", None, Some("x")),
            ("real/repo/../../x.yaml", None, None),
            ("link/repo/docs/../n.md", Some("n.md"), Some("n.md")),
        ] {
            let at = d.0.join(path);
            assert_eq!(lexical(&root, &at), text.map(PathBuf::from), "{path}");
            assert_eq!(enter(&root, &at), walked.map(PathBuf::from), "{path}");
            let place = config_place(&root, &at);
            assert_eq!(place.dots_through_link, text != walked, "{path}");
        }
        let place = config_place(&root, &d.0.join("link/repo/inner/../a.md"));
        assert_eq!(
            place.spelled,
            [PathBuf::from("inner/../a.md"), PathBuf::from("a.md")]
        );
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
