//! `urzua roadmap` (`ADR-82`, `MILE-182`): waves, the ready set, the critical
//! path, what each record blocks and a grouping, computed from the records and
//! printed as JSON. `--format html` writes the same roadmap as one page, or
//! serves it with `--serve` through `board_server`. Read-only; nothing is
//! stored. Stdout stays JSON either way.
//!
//! Implements: MILE-182, MILE-410

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::ExitCode;

use urzua_core::report::{
    FailingAs, Failure, FailureKind, Notice, Report, ReportStatus, RoadmapReport,
};
use urzua_core::rules::Roadmap;

use super::roadmap_page::{render, Facts};
use crate::emit;
use crate::session::{emit_or_not_run, Session, Workspace};

/// The file `urzua roadmap --format html` writes when `--out` is not given.
const DEFAULT_FILE: &str = ".urzua/cache/roadmap.html";

pub struct RoadmapArgs {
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
            args.port,
            args.allowed_hosts,
        )
    } else if args.html {
        write_file(config_path, args.out)
    } else {
        run_inner(config_path)
    })
}

fn compute(session: &Session) -> Roadmap {
    let Session {
        repo_root,
        config,
        discovered,
        records,
        ..
    } = session;
    let mut roadmap = urzua_core::rules::compute_roadmap(records, config);
    // A type that declares `delivery.items` reports its item counts (`ADR-96`).
    if records.iter().any(|r| r.items.is_some()) {
        crate::file_texts::with_locator_env(repo_root, config, &discovered.paths, records, |env| {
            urzua_core::rules::add_item_counts(&mut roadmap, records, config, env);
        });
    }
    roadmap
}

fn run_inner(config_path: Option<PathBuf>) -> Result<ExitCode, Failure> {
    let session = Session::open(config_path)?;
    let roadmap = compute(&session);
    Ok(emit(&RoadmapReport {
        status: ReportStatus::Ok,
        roadmap,
        notices: Vec::new(),
    }))
}

/// The page, and the roadmap it was drawn from. A record is marked past its
/// target by `schedule.past-target` itself, so the page and `check` agree on
/// what is late and what is done.
pub(super) fn build_page(
    config_path: &Option<PathBuf>,
    served: bool,
) -> Result<(String, Roadmap), Failure> {
    let session = Session::open(config_path.clone())?;
    let roadmap = compute(&session);
    let now = if served {
        urzua_io::evaluation_unix_at_call()
    } else {
        urzua_io::now_unix()
    };
    let ids: HashMap<&std::path::Path, String> = session
        .records
        .iter()
        .filter_map(|r| urzua_core::rules::record_id(r).map(|id| (r.path.as_path(), id)))
        .collect();
    let (_, findings) =
        urzua_core::rules::schedule_past_target(&session.records, &session.config, now);
    let past_target: HashSet<String> = findings
        .iter()
        .filter(|f| f.action_source.variant == "past-target")
        .filter_map(|f| ids.get(f.file.as_path()).cloned())
        .collect();
    let titles: HashMap<String, String> = session
        .records
        .iter()
        .filter_map(|r| {
            let id = urzua_core::rules::record_id(r)?;
            let text = session.full_text.get(&r.path)?;
            Some((id, urzua_core::rules::title_in_text(r, text)?))
        })
        .collect();
    let today = urzua_io::date_of_unix(now).unwrap_or_default();
    let page = render(&Facts {
        roadmap: &roadmap,
        titles,
        past_target,
        today: &today,
        generated: &urzua_io::read_instant(),
        served,
    });
    Ok((page, roadmap))
}

fn write_file(config_path: Option<PathBuf>, out: Option<PathBuf>) -> Result<ExitCode, Failure> {
    let target = match out {
        Some(path) => path,
        None => Workspace::open(&[], config_path.clone())?
            .repo_root
            .join(DEFAULT_FILE),
    };
    let (page, roadmap) = build_page(&config_path, false)?;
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
        notices: Vec::new(),
    }))
}
