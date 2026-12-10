//! `urzua roadmap` (`ADR-82`, `MILE-182`): waves, the ready set, the critical
//! path, what each record blocks and a grouping, computed from the records and
//! printed as JSON. `--format html` writes the same roadmap as one page, or
//! serves it with `--serve` through `board_server`. Read-only; nothing is
//! stored. Stdout stays JSON either way.
//!
//! With `--repo` (repeatable) it reads each repository under its own
//! configuration and merges them into one roadmap, every id qualified by the
//! repository's directory name, a citation `<repository>:<id>` resolving to a
//! record in a repository that is read (`RFC-50`).
//!
//! Implements: MILE-182, MILE-410

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::ExitCode;

use urzua_core::report::{
    FailingAs, Failure, FailureKind, Notice, ReadAt, Report, ReportStatus, RoadmapReport,
};
use urzua_core::rules::Roadmap;

use super::at_ref::{self, AtRef};
use super::roadmap_page::{render, Facts};
use crate::emit;
use crate::session::{emit_or_not_run, Session, Workspace};

/// The file `urzua roadmap --format html` writes when `--out` is not given.
const DEFAULT_FILE: &str = ".urzua/cache/roadmap.html";

pub struct RoadmapArgs {
    pub repos: Vec<PathBuf>,
    pub at: Option<String>,
    pub html: bool,
    pub out: Option<PathBuf>,
    pub serve: bool,
    pub port: u16,
    pub allowed_hosts: Vec<String>,
}

/// What `urzua roadmap --format html --out` printed.
#[derive(serde::Serialize)]
struct RoadmapFileReport {
    status: ReportStatus,
    file: PathBuf,
    bytes: usize,
    record_count: usize,
    wave_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    read_at: Option<ReadAt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
}

impl Report for RoadmapFileReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

pub fn run(config_path: Option<PathBuf>, args: RoadmapArgs) -> ExitCode {
    emit_or_not_run(if !args.html && (args.out.is_some() || args.serve) {
        Err(Failure::usage("--out and --serve need --format html"))
    } else if args.serve {
        super::board_server::serve(
            super::board_server::Page::Roadmap,
            config_path,
            args.repos,
            args.at,
            args.port,
            args.allowed_hosts,
        )
    } else if args.html {
        write_file(config_path, &args.repos, args.at.as_deref(), args.out)
    } else {
        run_inner(config_path, &args.repos, args.at.as_deref())
    })
}

fn add_items(roadmap: &mut Roadmap, session: &Session, repository: Option<&str>) {
    let Session {
        repo_root,
        config,
        discovered,
        records,
        ..
    } = session;
    // A type that declares `delivery.items` reports its item counts (`ADR-96`).
    if records.iter().any(|r| r.items.is_some()) {
        crate::file_texts::with_locator_env(repo_root, config, &discovered.paths, records, |env| {
            urzua_core::rules::add_item_counts(roadmap, records, config, env, repository);
        });
    }
}

/// One repository read for the roadmap, or the several `--repo` names.
struct Read {
    name: Option<String>,
    session: Session,
    at: Option<AtRef>,
}

/// The repositories a run reads: the current one first, then each `--repo`.
/// Without `--repo` the one repository stays unqualified. A repository is
/// named by its directory; two with one name, or one named twice, would make
/// ids collide, so the run stops instead of merging them.
fn open_all(
    config_path: &Option<PathBuf>,
    repos: &[PathBuf],
    rev: Option<&str>,
) -> Result<Vec<Read>, Failure> {
    let (primary, at) = at_ref::open_session(rev, config_path)?;
    if repos.is_empty() {
        return Ok(vec![Read {
            name: None,
            session: primary,
            at,
        }]);
    }
    let mut sessions = vec![(primary, at)];
    for path in repos {
        sessions.push((
            Session::open_with(std::slice::from_ref(path), None, |_, _, _| Ok(()))?
                .refusing_escaping_records()?,
            None,
        ));
    }
    let mut reads: Vec<Read> = Vec::new();
    for (session, at) in sessions {
        let name = session
            .repo_root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty() && !n.contains(':'))
            .ok_or_else(|| {
                Failure::usage(format!(
                    "{} has no directory name to qualify its records with",
                    session.repo_root.display()
                ))
            })?;
        if let Some(earlier) = reads
            .iter()
            .find(|r| r.name.as_deref() == Some(name.as_str()))
        {
            return Err(Failure::usage(
                if earlier.session.repo_root == session.repo_root {
                    format!("{} is named more than once", session.repo_root.display())
                } else {
                    format!(
                        "{} and {} are both named '{name}', so their record ids would collide",
                        earlier.session.repo_root.display(),
                        session.repo_root.display()
                    )
                },
            ));
        }
        reads.push(Read {
            name: Some(name),
            session,
            at,
        });
    }
    Ok(reads)
}

/// Fails before a server listens when the repositories cannot be read.
pub(super) fn check_repos(
    config_path: &Option<PathBuf>,
    repos: &[PathBuf],
    rev: Option<&str>,
) -> Result<(), Failure> {
    open_all(config_path, repos, rev).map(|_| ())
}

fn compute(reads: &[Read]) -> Roadmap {
    let [Read {
        name: None,
        session,
        ..
    }] = reads
    else {
        let siblings: std::collections::BTreeSet<String> =
            reads.iter().filter_map(|r| r.name.clone()).collect();
        let parts = reads
            .iter()
            .map(|r| {
                let name = r.name.clone().unwrap_or_default();
                let part = urzua_core::rules::with_name_id_prefixes(&r.session.config, || {
                    let others = siblings.iter().filter(|s| **s != name).cloned().collect();
                    urzua_core::rules::prepare_roadmap(
                        &r.session.records,
                        &r.session.config,
                        Some(&name),
                        &others,
                    )
                });
                (name, part)
            })
            .collect();
        let mut roadmap = urzua_core::rules::merge_roadmaps(parts);
        for r in reads {
            add_items(&mut roadmap, &r.session, r.name.as_deref());
        }
        return roadmap;
    };
    let mut roadmap = urzua_core::rules::compute_roadmap(&session.records, &session.config);
    add_items(&mut roadmap, session, None);
    roadmap
}

fn run_inner(
    config_path: Option<PathBuf>,
    repos: &[PathBuf],
    rev: Option<&str>,
) -> Result<ExitCode, Failure> {
    let reads = open_all(&config_path, repos, rev)?;
    let roadmap = compute(&reads);
    Ok(emit(&RoadmapReport {
        status: ReportStatus::Ok,
        roadmap,
        read_at: read_at_of(&reads),
        notices: Vec::new(),
    }))
}

fn read_at_of(reads: &[Read]) -> Option<ReadAt> {
    reads
        .first()
        .and_then(|r| r.at.as_ref())
        .map(|a| a.read_at.clone())
}

/// The page, and the roadmap it was drawn from. A record is marked past its
/// target by `schedule.past-target` itself, so the page and `check` agree on
/// what is late and what is done.
pub(super) fn build_page(
    config_path: &Option<PathBuf>,
    repos: &[PathBuf],
    rev: Option<&str>,
    served: bool,
) -> Result<(String, Roadmap, Option<ReadAt>), Failure> {
    let reads = open_all(config_path, repos, rev)?;
    let roadmap = compute(&reads);
    let now = if served {
        urzua_io::evaluation_unix_at_call()
    } else {
        urzua_io::now_unix()
    };
    let qualify = |read: &Read, id: String| match &read.name {
        Some(name) => format!("{name}:{id}"),
        None => id,
    };
    let mut past_target: HashSet<String> = HashSet::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    for read in &reads {
        let session = &read.session;
        let ids: HashMap<&std::path::Path, String> = session
            .records
            .iter()
            .filter_map(|r| urzua_core::rules::record_id(r).map(|id| (r.path.as_path(), id)))
            .collect();
        let (_, findings) =
            urzua_core::rules::schedule_past_target(&session.records, &session.config, now);
        past_target.extend(
            findings
                .iter()
                .filter(|f| f.action_source.variant == "past-target")
                .filter_map(|f| ids.get(f.file.as_path()).cloned())
                .map(|id| qualify(read, id)),
        );
        titles.extend(session.records.iter().filter_map(|r| {
            let id = urzua_core::rules::record_id(r)?;
            let text = session.full_text.get(&r.path)?;
            Some((
                qualify(read, id),
                urzua_core::rules::title_in_text(r, text)?,
            ))
        }));
    }
    let today = urzua_io::date_of_unix(now).unwrap_or_default();
    let page = render(&Facts {
        roadmap: &roadmap,
        titles,
        past_target,
        today: &today,
        generated: &urzua_io::read_instant(),
        served,
    });
    Ok((page, roadmap, read_at_of(&reads)))
}

fn write_file(
    config_path: Option<PathBuf>,
    repos: &[PathBuf],
    rev: Option<&str>,
    out: Option<PathBuf>,
) -> Result<ExitCode, Failure> {
    let target = match out {
        Some(path) => path,
        None => Workspace::open(&[], config_path.clone())?
            .repo_root
            .join(DEFAULT_FILE),
    };
    let (page, roadmap, read_at) = build_page(&config_path, repos, rev, false)?;
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))
            .failing(FailureKind::Environment)?;
    }
    std::fs::write(&target, &page)
        .map_err(|e| format!("could not write {}: {e}", target.display()))
        .failing(FailureKind::Environment)?;
    Ok(emit(&RoadmapFileReport {
        status: ReportStatus::Ok,
        file: target,
        bytes: page.len(),
        record_count: roadmap.records.0.len(),
        wave_count: roadmap.waves.len(),
        read_at,
        notices: Vec::new(),
    }))
}
