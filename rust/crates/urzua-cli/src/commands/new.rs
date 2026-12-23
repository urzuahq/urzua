//! `urzua new` (SPEC-12): creates a record from the configured template with
//! a stable ID assigned (ADR-0003). Never asks the author to pick a number
//! -- scans the type's directory for the highest existing prefix and takes
//! the next one.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::NewDecl;
use urzua_core::placeholders::NAME;
use urzua_core::report::Failure;
use urzua_core::report::{
    CouldNotRun, NewReport, Notice, NoticeSeverity, PullRefsReport, ReportStatus, SkippedNumber,
    SkippedReason,
};

use super::new_refs::{self, FetchFailure, LockOutcome};

use crate::session::Workspace;
use crate::{emit, NOTICE_IDENTITY};

fn fail(failure: Failure) -> ExitCode {
    emit(&CouldNotRun::from_failure(failure))
}

pub fn run(
    config_path: Option<PathBuf>,
    record_type: String,
    title: Option<String>,
    by: Option<String>,
    folder: Option<PathBuf>,
    name: Option<String>,
) -> ExitCode {
    let Workspace {
        repo_root,
        config_path,
        config,
    } = match Workspace::open(&[], config_path) {
        Ok(session) => session,
        Err(e) => return emit(&CouldNotRun::from_failure(e)),
    };

    let (type_config, dir) =
        match type_and_folder(&repo_root, &config, &config_path, &record_type, folder) {
            Ok(pair) => pair,
            Err(why) => return fail(Failure::usage(why)),
        };

    let target = NewTarget {
        repo_root: &repo_root,
        config: &config,
        record_type: &record_type,
        type_config,
        dir: &dir,
        title,
        by,
    };
    match name_identity(&record_type, type_config, name) {
        Ok(None) => run_numbered(target),
        Ok(Some((compiled, name))) => run_named(target, &compiled, name),
        Err(failure) => fail(failure),
    }
}

/// What `new` writes and where, whichever way the record is identified.
struct NewTarget<'a> {
    repo_root: &'a Path,
    config: &'a urzua_core::config::Config,
    record_type: &'a str,
    type_config: &'a urzua_core::config::RecordTypeConfig,
    dir: &'a Path,
    title: Option<String>,
    by: Option<String>,
}

/// `new` for a numbered type: the number taken past every claimed one.
fn run_numbered(target: NewTarget<'_>) -> ExitCode {
    let NewTarget {
        repo_root,
        config,
        record_type,
        type_config,
        dir,
        title,
        by,
    } = target;
    let opts = &config.new;
    let mut notices: Vec<Notice> = Vec::new();
    let mut pull = disabled_pull_report();
    // Held to the end of the run: the file write happens under the lock.
    let _lock = match scan_pull_requests(repo_root, opts, &mut pull, &mut notices) {
        Ok(lock) => lock,
        Err(why) => return fail(Failure::environment(why)),
    };

    let Numbered {
        declared,
        compiled,
        display_number,
        skipped,
    } = match number_record(
        repo_root,
        record_type,
        type_config,
        opts,
        &mut pull,
        &mut notices,
    ) {
        Ok(n) => n,
        Err(why) => return fail(Failure::environment(why)),
    };

    let title = title.unwrap_or_else(|| "Title".to_string());
    let (type_prefix, filename) = match build_filename(
        record_type,
        type_config,
        &title,
        display_number,
        declared.as_ref().zip(compiled.as_ref()),
    ) {
        Ok(pair) => pair,
        Err(why) => return fail(Failure::usage(why)),
    };

    let stable_id = urzua_id::StableId::generate();
    let identity = match resolve_author(by.as_deref(), repo_root) {
        Ok(id) => id,
        Err(failure) => return fail(failure),
    };

    let (content, to_fill, option_defaults) = render_record(&NewRecordInputs {
        repo_root,
        record_type,
        type_config,
        compiled: compiled.as_ref(),
        type_prefix: &type_prefix,
        filename: &filename,
        display_number,
        title: &title,
        stable_id: stable_id.as_str(),
        author: &identity.name,
        today: &urzua_io::today(),
    });

    let (write_dir, file_path) = record_file_path(type_config, dir, &filename);
    let gate = config.authority.as_ref();
    if let Err(why) = write_new_record(gate, repo_root, &write_dir, &file_path, &content) {
        return fail(Failure::environment(why));
    }

    push_closing_notices(&mut notices, identity.warning, type_config, record_type);

    emit(&NewReport {
        status: ReportStatus::Ok,
        stage: needs_staging(config),
        path: repo_relative(repo_root, &file_path),
        display_number: Some(display_number),
        name: None,
        stable_id: Some(stable_id.as_str().to_string()),
        pull_refs: pull,
        skipped,
        to_fill,
        option_defaults,
        status_from: urzua_core::new_record::status_from(type_config),
        notices,
    })
}

/// The folder the record is written into and its file: `<dir>/<filename>`,
/// or under `layout: folder` `<dir>/<filename without .md>/<entry>`
/// (`ADR-111`).
fn record_file_path(
    type_config: &urzua_core::config::RecordTypeConfig,
    dir: &Path,
    filename: &str,
) -> (PathBuf, PathBuf) {
    match type_config.folder_entry() {
        Some(entry) => {
            let stem = urzua_core::record::strip_md_extension(filename).unwrap_or(filename);
            let folder = dir.join(stem);
            let file = folder.join(entry);
            (folder, file)
        }
        None => (dir.to_path_buf(), dir.join(filename)),
    }
}

/// The type's name identity and the `--name` given, when the type declares
/// name ids (`ADR-112`); `None` for a numbered type, which refuses `--name`.
fn name_identity(
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
    name: Option<String>,
) -> Result<Option<(urzua_core::document_model::CompiledIdentity, Option<String>)>, Failure> {
    match compile_declared_identity(record_type, type_config) {
        Ok((_, Some(compiled))) if compiled.is_name() => Ok(Some((compiled, name))),
        Err(why) => Err(Failure::usage(why)),
        Ok(_) if name.is_some() => Err(Failure::usage(format!(
            "--name is read only by a record type that declares `identity: {{from: name}}`; record type '{record_type}' is numbered"
        ))),
        Ok(_) => Ok(None),
    }
}

/// `new` for a type whose id is the record's name (`ADR-112` point 6): the
/// name is `--name` verbatim, else derived from the title; no number is
/// assigned, a `Stable-Id` still is, and a name the type already holds is
/// refused, never suffixed.
fn run_named(
    target: NewTarget<'_>,
    compiled: &urzua_core::document_model::CompiledIdentity,
    name: Option<String>,
) -> ExitCode {
    let NewTarget {
        repo_root,
        config,
        record_type,
        type_config,
        dir,
        title,
        by,
    } = target;
    let title = title.unwrap_or_else(|| "Title".to_string());
    let (name, source) =
        match chosen_name(repo_root, record_type, type_config, compiled, &title, name) {
            Ok(chosen) => chosen,
            Err(failure) => return fail(failure),
        };
    let mut notices: Vec<Notice> = Vec::new();
    let type_prefix = type_prefix(record_type, type_config);
    let filename = format!("{name}.md");
    let stable_id = urzua_id::StableId::generate();
    let identity = match resolve_author(by.as_deref(), repo_root) {
        Ok(id) => id,
        Err(failure) => return fail(failure),
    };
    let template = read_template(repo_root, record_type);
    let id_field: Vec<(&str, &str)> = compiled
        .id_field()
        .map(|f| (f, name.as_str()))
        .into_iter()
        .collect();
    let today = urzua_io::today();
    let spec = urzua_core::new_record::ScaffoldSpec {
        header_fields: &id_field,
        ..urzua_core::new_record::ScaffoldSpec::plain(
            type_config,
            Some(compiled),
            &type_prefix,
            &filename,
            0,
            &title,
            stable_id.as_str(),
            &identity.name,
            &today,
        )
    };
    let (content, to_fill, option_defaults) =
        urzua_core::new_record::scaffold_record_detailed(&spec, template.as_deref());
    let (write_dir, file_path) = record_file_path(type_config, dir, &filename);
    if let Err(why) = write_new_record(
        config.authority.as_ref(),
        repo_root,
        &write_dir,
        &file_path,
        &content,
    ) {
        return fail(Failure::environment(why));
    }
    push_closing_notices(&mut notices, identity.warning, type_config, record_type);
    emit(&NewReport {
        status: ReportStatus::Ok,
        stage: needs_staging(config),
        path: repo_relative(repo_root, &file_path),
        display_number: None,
        name: Some(urzua_core::report::NewName { id: name, source }),
        stable_id: Some(stable_id.as_str().to_string()),
        pull_refs: disabled_pull_report(),
        skipped: Vec::new(),
        to_fill,
        option_defaults,
        status_from: urzua_core::new_record::status_from(type_config),
        notices,
    })
}

/// The name a new record takes: `--name` verbatim, else derived from the
/// title; refused outside the grammar or when the type already holds it.
fn chosen_name(
    repo_root: &Path,
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
    compiled: &urzua_core::document_model::CompiledIdentity,
    title: &str,
    name: Option<String>,
) -> Result<(String, urzua_core::report::NameSource), Failure> {
    use urzua_core::document_model::is_name_id;
    let (name, source) = match name {
        Some(given) if is_name_id(&given) => (given, urzua_core::report::NameSource::Given),
        Some(given) => {
            return Err(Failure::usage(format!(
                "--name '{given}' is not a name id: use lowercase letters, digits and hyphens, not all digits"
            )))
        }
        None => {
            let derived = urzua_core::new_record::slugify(title);
            if !is_name_id(&derived) {
                return Err(Failure::usage(format!(
                    "title '{title}' derives the name '{derived}', which is empty or all digits; pass --name"
                )));
            }
            (derived, urzua_core::report::NameSource::Derived)
        }
    };
    let existing =
        named_record_path(repo_root, type_config, compiled, &name).map_err(Failure::environment)?;
    let Some(existing) = existing else {
        return Ok((name, source));
    };
    let argv = ["urzua", "new", record_type, title, "--name", NAME];
    let next =
        urzua_core::report::NextAction::runs_as_printed(argv, "a name this type does not hold yet")
            .with_input(NAME, "--name", "a name id this type does not hold yet");
    Err(Failure::with_next(
        urzua_core::report::FailureKind::Usage,
        format!(
            "record type '{record_type}' already holds the name '{name}' ({}); a name is never suffixed to make it unique, so pass --name with another",
            existing.display()
        ),
        next,
    ))
}

/// The record of the type that already holds `name`, in any of its
/// directories (one id namespace, `MILE-130`).
fn named_record_path(
    repo_root: &Path,
    type_config: &urzua_core::config::RecordTypeConfig,
    compiled: &urzua_core::document_model::CompiledIdentity,
    name: &str,
) -> Result<Option<PathBuf>, String> {
    for declared_dir in type_config.all_dirs() {
        let mut pending = vec![repo_root.join(declared_dir)];
        while let Some(folder) = pending.pop() {
            let entries = match std::fs::read_dir(&folder) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("could not read {}: {e}", folder.display())),
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
                let Some(file_name) = entry.file_name().into_string().ok() else {
                    continue;
                };
                if let Some(entry_file) = type_config.folder_entry() {
                    if !is_dir {
                        continue;
                    }
                    let record = path.join(entry_file);
                    if record.is_file()
                        && compiled.identify(&file_name).name.as_deref() == Some(name)
                    {
                        return Ok(Some(repo_relative(repo_root, &record)));
                    }
                    if type_config.recursive {
                        pending.push(path);
                    }
                    continue;
                }
                if type_config.recursive && is_dir {
                    pending.push(path);
                    continue;
                }
                if !urzua_core::record::is_governed_record_filename(&file_name)
                    || type_config.excludes(&file_name)
                {
                    continue;
                }
                if compiled.identify(&file_name).name.as_deref() == Some(name) {
                    return Ok(Some(repo_relative(repo_root, &path)));
                }
            }
        }
    }
    Ok(None)
}

/// The record type and the absolute folder the record is written into.
fn type_and_folder<'a>(
    repo_root: &Path,
    config: &'a urzua_core::config::Config,
    config_path: &Path,
    record_type: &str,
    folder: Option<PathBuf>,
) -> Result<(&'a urzua_core::config::RecordTypeConfig, PathBuf), String> {
    let type_config = lookup_record_type(config, record_type, config_path)?;
    let dir = target_dir(repo_root, type_config, record_type, folder.as_deref())?;
    Ok((type_config, repo_root.join(dir)))
}

/// The repository-relative folder the record is written into: `--in` when
/// given, which must be a folder the type owns (`MILE-254`), else the type's
/// `dir`.
fn target_dir(
    repo_root: &Path,
    type_config: &urzua_core::config::RecordTypeConfig,
    record_type: &str,
    folder: Option<&Path>,
) -> Result<PathBuf, String> {
    let Some(folder) = folder else {
        return Ok(PathBuf::from(&type_config.dir));
    };
    let rel = crate::discovery::relative_to_root(repo_root, folder)?;
    // Ownership is judged on the spelling, so a link would let the record land
    // in a folder the spelling does not name.
    let mut at = repo_root.to_path_buf();
    for component in rel.components() {
        at.push(component);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!(
                "--in {}: {} is a symbolic link; name the folder it leads to",
                rel.display(),
                at.strip_prefix(repo_root).unwrap_or(&at).display()
            ));
        }
    }
    if type_config.owns_dir(Some(&rel)) {
        return Ok(rel);
    }
    let dirs = type_config
        .all_dirs()
        .map(|d| format!("'{d}'"))
        .collect::<Vec<_>>()
        .join(", ");
    Err(if type_config.recursive {
        format!(
            "--in {}: record type '{record_type}' holds records in {dirs} and the folders beneath them; name one of those",
            rel.display()
        )
    } else {
        format!(
            "--in {}: record type '{record_type}' holds records only directly in {dirs}; name one of those, or declare the type `recursive` to use folders beneath them",
            rel.display()
        )
    })
}

/// The author `new` names in the record (`--by`, `gh`, `git config`).
fn resolve_author(
    by: Option<&str>,
    repo_root: &Path,
) -> Result<urzua_io::ResolvedIdentity, Failure> {
    urzua_io::resolve_identity(by, repo_root)
        .map_err(|e| Failure::usage(format!("could not resolve an identity: {e}")))
}

/// An untracked record is not examined unless the repository opts in
/// (`ADR-92`), so `check` would read a new record as nothing until it is staged.
fn needs_staging(config: &urzua_core::config::Config) -> bool {
    !config.discovery.include_untracked
}

fn repo_relative(repo_root: &std::path::Path, path: &std::path::Path) -> PathBuf {
    path.strip_prefix(repo_root).unwrap_or(path).to_path_buf()
}

/// The type prefix and the file name of the new record.
pub(crate) fn build_filename(
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
    title: &str,
    display_number: u32,
    declared_identity: Option<(
        &urzua_core::document_model::IdentityDecl,
        &urzua_core::document_model::CompiledIdentity,
    )>,
) -> Result<(String, String), String> {
    // A slug-less filename (`ADR-6-.md`) is not one the numbering scan or
    // the identity index recognise as a record, so the next `new` would
    // reissue the same number. Refuse before anything is written.
    let slug = urzua_core::new_record::slugify(title);
    if slug.is_empty() {
        return Err(format!(
            "title '{title}' has no ASCII letters or digits to build a filename slug from -- give it a title containing at least one"
        ));
    }
    let type_prefix = type_prefix(record_type, type_config);
    // Never zero-padded by default (ADR-36 amendment): padding doesn't solve
    // lexicographic sort order permanently, only defers the break. A declared
    // pattern that requires padding is the one reason to pad, and the name is
    // fitted to it before anything is written.
    let filename = match declared_identity {
        Some((decl, identity)) => urzua_core::new_record::declared_file_name(
            identity,
            decl.pattern.as_deref().unwrap_or_default(),
            &type_prefix,
            display_number,
            &slug,
        )?,
        None => format!("{type_prefix}-{display_number}-{slug}.md"),
    };
    Ok((type_prefix, filename))
}

pub(crate) fn lookup_record_type<'a>(
    config: &'a urzua_core::config::Config,
    record_type: &str,
    config_path: &std::path::Path,
) -> Result<&'a urzua_core::config::RecordTypeConfig, String> {
    let Some(type_config) = config.record_types.get(record_type) else {
        return Err(format!(
            "unrecognized record type '{record_type}' -- see `record_types:` in {}",
            config_path.display()
        ));
    };

    if let Some(refusal) = scaffold_refusal(record_type, type_config) {
        return Err(refusal);
    }
    Ok(type_config)
}

/// Why `urzua new` cannot create a record of this type, or `None` when it can.
/// `none` declares this type has nowhere for a header, and therefore nowhere to
/// write a `Stable-Id` -- generating a record with no identity would be worse
/// than refusing (`ADR-50`).
///
/// Also refused: a declared identity pattern that does not compile. Whether
/// the pattern reads back the name `urzua new` builds depends on the number
/// and the title, so `build_filename` decides that after numbering.
pub(crate) fn scaffold_refusal(
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
) -> Option<String> {
    if type_config.header_shape == urzua_core::header::HeaderShape::None {
        return Some(format!(
            "record type '{record_type}' declares header_shape: none -- urzua new cannot generate an identity for a type with no header"
        ));
    }
    compile_declared_identity(record_type, type_config).err()
}

/// The prefix a record's file name opens with (`ADR-36`): the type's declared
/// `prefix`, otherwise the type name upper-cased.
pub(crate) fn type_prefix(
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
) -> String {
    type_config
        .prefix
        .clone()
        .unwrap_or_else(|| record_type.to_ascii_uppercase())
}

/// The checked-in template `urzua new` reads for a type, relative to the root.
pub(crate) fn template_path(record_type: &str) -> PathBuf {
    PathBuf::from(".urzua/templates").join(format!("{record_type}.md"))
}

/// What numbering a new record settles: the type's identity grammar and the
/// number taken.
pub(crate) struct Numbered {
    pub(crate) declared: Option<urzua_core::document_model::IdentityDecl>,
    pub(crate) compiled: Option<urzua_core::document_model::CompiledIdentity>,
    pub(crate) display_number: u32,
    skipped: Vec<SkippedReason>,
}

pub(crate) fn number_record(
    repo_root: &std::path::Path,
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
    opts: &NewDecl,
    pull: &mut PullRefsReport,
    notices: &mut Vec<Notice>,
) -> Result<Numbered, String> {
    let filenames = read_type_filenames(repo_root, type_config, record_type, notices)?;
    let (declared, compiled) = compile_declared_identity(record_type, type_config)?;
    let (display_number, skipped) = number_for_new_record(
        repo_root,
        type_config,
        &filenames,
        compiled.as_ref(),
        opts,
        pull,
        notices,
    )
    .map_err(|e| format!("record type '{record_type}': {e}"))?;
    Ok(Numbered {
        declared,
        compiled,
        display_number,
        skipped,
    })
}

pub(crate) fn disabled_pull_report() -> PullRefsReport {
    PullRefsReport {
        fetched: false,
        reason: Some("disabled".to_string()),
        remote: None,
        refs: 0,
        worktrees_scanned: 0,
        skipped_numbers: Vec::new(),
    }
}

/// The number the new record takes: past the highest in the type's
/// directories and, with `new.check_open_prs`, past those open pull requests
/// claim.
fn number_for_new_record(
    repo_root: &std::path::Path,
    type_config: &urzua_core::config::RecordTypeConfig,
    filenames: &[String],
    compiled: Option<&urzua_core::document_model::CompiledIdentity>,
    opts: &NewDecl,
    pull: &mut PullRefsReport,
    notices: &mut Vec<Notice>,
) -> Result<(u32, Vec<SkippedReason>), String> {
    let number_of = |name: &str| -> Option<u32> {
        match compiled {
            Some(identity) => urzua_core::new_record::declared_number(identity, name),
            None => urzua_core::new_record::parse_record_filename(name).map(|(_, n)| n),
        }
    };
    assign_display_number(
        repo_root,
        type_config,
        filenames,
        &number_of,
        opts.check_open_prs.then_some(opts),
        pull,
        notices,
    )
}

fn push_closing_notices(
    notices: &mut Vec<Notice>,
    identity_warning: Option<String>,
    type_config: &urzua_core::config::RecordTypeConfig,
    record_type: &str,
) {
    // Every record gets a `Stable-Id` (`ADR-21`). A closed field set
    // (`known_fields`) that does not list it is a configuration inconsistency
    // the author must resolve, so it is disclosed below rather than answered by
    // writing a record with no identity (`BUG-182` had omitted it).
    let admits_stable_id = type_config.known_fields.is_none()
        || type_config
            .declared_fields()
            .contains(&urzua_core::values::FieldName::new("Stable-Id"));
    notices.extend(identity_warning.into_iter().map(|message| Notice {
        severity: NoticeSeverity::Warning,
        subject: NOTICE_IDENTITY.to_string(),
        message,
        detail: None,
    }));
    if !admits_stable_id {
        notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: "stable-id".to_string(),
            message: format!(
                "record type '{record_type}' declares a closed field set (`known_fields`) that does not list \
                 `Stable-Id`, yet every record type gets one (ADR-21); the new record carries it and \
                 `header.field-set-consistency` will report it until `Stable-Id` is added to the type's `known_fields`"
            ),
            detail: None,
        });
    }
}

/// The open-pull-request check (`ADR-93`), only when the repository opts in: fetch
/// the pull-request head refs, then take the numbering lock. The fetch comes first
/// so the lock is not held across the network; the lock is held from here to the
/// file write, and the directories are read under it. An `Err` is a lock that
/// timed out.
pub(crate) fn scan_pull_requests(
    repo_root: &std::path::Path,
    opts: &NewDecl,
    pull: &mut PullRefsReport,
    notices: &mut Vec<Notice>,
) -> Result<Option<new_refs::NumberingLock>, String> {
    if !opts.check_open_prs {
        return Ok(None);
    }
    let mut held = None;
    pull.remote = Some(opts.remote.clone());
    match new_refs::fetch_pull_refs(repo_root, opts) {
        Ok(()) => {
            pull.fetched = true;
            pull.reason = None;
        }
        Err(failure) => {
            pull.reason = Some(failure.reason().to_string());
            let detail = match &failure {
                FetchFailure::Offline(why) => format!("offline: {why}"),
                FetchFailure::Timeout => {
                    format!("timed out after {}s", opts.fetch_timeout_seconds)
                }
            };
            let message = format!(
                "could not fetch pull request refs from '{}' ({detail}); numbering from the local refs, so a number claimed on an unfetched pull request will not be seen",
                opts.remote
            );
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: NOTICE_PULL_REFS.to_string(),
                message,
                detail: None,
            });
        }
    }
    pull.refs = new_refs::count_pull_refs(repo_root);
    match new_refs::acquire_lock(repo_root, opts.lock_timeout_seconds, opts.stale_lock_seconds) {
        LockOutcome::Held(lock) => held = Some(lock),
        LockOutcome::Unavailable(why) => notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: NOTICE_PULL_REFS.to_string(),
            message: format!(
                "the numbering lock was not taken ({why}); a concurrent `urzua new` could take the same number"
            ),
            detail: None,
        }),
        LockOutcome::TimedOut(why) => return Err(why),
    }
    notices.push(Notice {
        severity: NoticeSeverity::Info,
        subject: NOTICE_PULL_REFS.to_string(),
        message: "separate clones are not scanned: a record created and not pushed in another clone of this repository is invisible to numbering, and to the fetch".to_string(),
        detail: None,
    });
    Ok(held)
}

/// One namespace across every directory the type declares (`MILE-130`):
/// the number is taken past the highest in any of them. The primary `dir`
/// must be readable; an extra directory that is absent holds no ids, so it
/// is skipped with a notice (`type.dir-matches-nothing` reports it).
fn read_type_filenames(
    repo_root: &std::path::Path,
    type_config: &urzua_core::config::RecordTypeConfig,
    record_type: &str,
    notices: &mut Vec<Notice>,
) -> Result<Vec<String>, String> {
    let mut filenames: Vec<String> = Vec::new();
    for (index, declared_dir) in type_config.all_dirs().enumerate() {
        let dir = repo_root.join(declared_dir);
        match entry_names(
            repo_root,
            declared_dir,
            type_config.recursive,
            type_config.folder_entry().is_some(),
        ) {
            Ok(names) => filenames.extend(names),
            Err(e) if index > 0 && e.kind() == std::io::ErrorKind::NotFound => {
                let message = format!(
                    "extra_dirs entry '{declared_dir}' of record type '{record_type}' does not exist; numbering without it"
                );
                notices.push(directory_notice(message));
            }
            // The first record of a type: its directory does not exist yet and
            // is created when the record is written.
            Err(e) if index == 0 && e.kind() == std::io::ErrorKind::NotFound => {
                let message = format!(
                    "{declared_dir} does not exist yet; creating it for the first {record_type} record"
                );
                notices.push(directory_notice(message));
            }
            Err(e) => return Err(format!("could not read {}: {e}", dir.display())),
        }
    }
    Ok(filenames)
}

/// Every entry name in the record directory `dir`, whatever its kind (a
/// folder or a link named like a record reserves its number), and with
/// `recursive` the names in every real folder beneath it (`MILE-254`). With
/// `folders` (`layout: folder`) a folder's name is also listed as `<name>.md`,
/// the file name its id is read as. An error only when `dir` itself cannot be
/// read.
fn entry_names(
    root: &Path,
    dir: &str,
    recursive: bool,
    folders: bool,
) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    let mut pending = vec![root.join(dir)];
    let mut first = true;
    while let Some(folder) = pending.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) if first => return Err(e),
            Err(_) => continue,
        };
        first = false;
        for entry in entries.flatten() {
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if recursive && is_dir {
                pending.push(entry.path());
            }
            if let Ok(name) = entry.file_name().into_string() {
                if folders && is_dir {
                    names.push(format!("{name}.md"));
                }
                names.push(name);
            }
        }
    }
    Ok(names)
}

/// What numbering says about a directory it found missing: on stderr and, as
/// the contract requires, in the report (`ADR-46`).
fn directory_notice(message: String) -> Notice {
    Notice {
        severity: NoticeSeverity::Info,
        subject: "numbering".to_string(),
        message,
        detail: None,
    }
}

/// The type's declared identity pattern, when it has one, decides which
/// numbers are taken and what a conforming file name is (`MILE-151`): the
/// generator reads the same grammar the checker does.
fn compile_declared_identity(
    record_type: &str,
    type_config: &urzua_core::config::RecordTypeConfig,
) -> Result<
    (
        Option<urzua_core::document_model::IdentityDecl>,
        Option<urzua_core::document_model::CompiledIdentity>,
    ),
    String,
> {
    let declared = match urzua_core::document_model::declared_model(record_type, type_config) {
        Ok(model) => model.and_then(|m| m.identity),
        Err(e) => return Err(e.to_string()),
    };
    let compiled = match declared
        .as_ref()
        .map(urzua_core::document_model::CompiledIdentity::compile)
        .transpose()
    {
        Ok(c) => c,
        Err(e) => return Err(format!("record type '{record_type}': {e}")),
    };
    Ok((declared, compiled))
}

/// What `render_record` needs to build the new record's text.
struct NewRecordInputs<'a> {
    repo_root: &'a std::path::Path,
    record_type: &'a str,
    type_config: &'a urzua_core::config::RecordTypeConfig,
    compiled: Option<&'a urzua_core::document_model::CompiledIdentity>,
    type_prefix: &'a str,
    filename: &'a str,
    display_number: u32,
    title: &'a str,
    stable_id: &'a str,
    author: &'a str,
    today: &'a str,
}

/// The type's checked-in template text, `None` when there is no such file or
/// it cannot be read as text: the one read `new` and `explain` share.
pub(crate) fn read_template(repo_root: &Path, record_type: &str) -> Option<String> {
    urzua_io::read_to_string(&repo_root.join(template_path(record_type))).ok()
}

/// Reads the type's checked-in template, if any, and hands it to the shared
/// scaffold in core.
fn render_record(
    inputs: &NewRecordInputs,
) -> (
    String,
    Vec<urzua_core::new_record::FieldToFill>,
    Vec<urzua_core::new_record::OptionDefault>,
) {
    let template = read_template(inputs.repo_root, inputs.record_type);
    urzua_core::new_record::scaffold_record_detailed(
        &urzua_core::new_record::ScaffoldSpec::plain(
            inputs.type_config,
            inputs.compiled,
            inputs.type_prefix,
            inputs.filename,
            inputs.display_number,
            inputs.title,
            inputs.stable_id,
            inputs.author,
            inputs.today,
        ),
        template.as_deref(),
    )
}

/// [`write_new_file`], refused when a path gate covers the new file: neither
/// `new` nor `waive` takes an actor, so neither can say a person runs it.
pub(crate) fn write_new_record(
    authority: Option<&urzua_core::authority::AuthorityDecl>,
    repo_root: &std::path::Path,
    dir: &std::path::Path,
    file_path: &std::path::Path,
    content: &str,
) -> Result<(), String> {
    let rel = file_path.strip_prefix(repo_root).unwrap_or(file_path);
    if let Some(refusal) = urzua_core::authority::path_gate_refusal(authority, rel, None) {
        return Err(refusal);
    }
    write_new_file(repo_root, dir, file_path, content)
}

/// Writes the record, refusing a path that leaves the repository and never
/// overwriting an existing file.
pub(crate) fn write_new_file(
    repo_root: &std::path::Path,
    dir: &std::path::Path,
    file_path: &std::path::Path,
    content: &str,
) -> Result<(), String> {
    // A record directory that is (or sits below) a symlink out of the
    // repository must not receive the new file.
    urzua_io::confine_to_root(repo_root, file_path)?;
    if let Err(e) = std::fs::create_dir_all(dir) {
        return Err(format!("could not create {}: {e}", dir.display()));
    }
    // `create_new` is atomic (matching `FixLock`'s own pattern) -- a
    // separate `exists()` check followed by `write` would leave a race
    // window where a concurrent `new` invocation for the same slug clobbers
    // the other's file instead of refusing.
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file_path)
        .and_then(|mut f| f.write_all(content.as_bytes()))
    {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!(
            "{} already exists -- refusing to overwrite",
            file_path.display()
        )),
        Err(e) => Err(format!("could not write {}: {e}", file_path.display())),
    }
}

/// Numbers `new` in the working tree, then skips past any a local branch or
/// remote-tracking ref already uses (`MILE-89`). With `scan` (`new.check_open_prs`,
/// `ADR-93`) it also reads the refs under `refs/urzua/pr` and the trees of every
/// sibling worktree, untracked files included. Git only. A git failure falls back
/// to the working-tree-only number and says so in a notice. It returns the number
/// and the numbers it skipped with their reasons, which are never printed
/// (`ADR-93`, Amendment of 2026-11-07).
fn assign_display_number(
    repo_root: &std::path::Path,
    type_config: &urzua_core::config::RecordTypeConfig,
    filenames: &[String],
    number_of: &dyn Fn(&str) -> Option<u32>,
    scan: Option<&NewDecl>,
    pull: &mut PullRefsReport,
    notices: &mut Vec<Notice>,
) -> Result<(u32, Vec<SkippedReason>), String> {
    let mut prefixes = vec!["refs/heads", "refs/remotes"];
    if scan.is_some() {
        prefixes.push(new_refs::PR_NAMESPACE);
    }
    let dirs: Vec<&str> = type_config.all_dirs().collect();
    let recursive = type_config.recursive;
    let mut claims = match other_ref_claims(repo_root, &dirs, type_config, &prefixes) {
        Ok(c) => c,
        Err(reason) => {
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: NOTICE_NUMBERING.to_string(),
                message: format!(
                    "numbering from the working tree only; could not read other refs ({reason}). \
                     A number claimed on an unmerged branch will not be seen."
                ),
                detail: None,
            });
            return urzua_core::new_record::next_display_number_by(filenames, number_of)
                .map(|number| (number, Vec::new()));
        }
    };
    if scan.is_some() {
        match new_refs::sibling_worktrees(repo_root) {
            Ok(siblings) => {
                for path in siblings {
                    if !path.is_dir() {
                        notices.push(Notice {
                            severity: NoticeSeverity::Warning,
                            subject: NOTICE_PULL_REFS.to_string(),
                            message: format!(
                                "worktree {} is listed by git but its directory is missing; skipped",
                                path.display()
                            ),
                            detail: None,
                        });
                        continue;
                    }
                    let mut names = Vec::new();
                    for dir in &dirs {
                        if let Ok(found) = entry_names(
                            &path,
                            dir,
                            recursive,
                            type_config.folder_entry().is_some(),
                        ) {
                            names.extend(found);
                        }
                    }
                    claims.push((format!("worktree {}", path.display()), names));
                    pull.worktrees_scanned += 1;
                }
            }
            Err(why) => notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: NOTICE_PULL_REFS.to_string(),
                message: format!(
                    "could not list the worktrees ({why}); a number drafted and untracked in a sibling worktree will not be seen"
                ),
                detail: None,
            }),
        }
    }
    let got =
        urzua_core::new_record::next_display_number_with_claims_by(filenames, &claims, number_of)?;
    let skipped = skipped_reasons(&got.skipped);
    pull.skipped_numbers = got
        .skipped
        .iter()
        .map(|(number, held_by)| SkippedNumber {
            number: *number,
            held_by: held_by.clone(),
        })
        .collect();
    Ok((got.number, skipped))
}

/// Subject of the notices about the pull-request refs, the lock and the worktrees.
const NOTICE_PULL_REFS: &str = "new.pull-refs";

/// Subject of the notice that numbering used the working tree alone.
const NOTICE_NUMBERING: &str = "new.numbering";

/// The reason a holder of a number is named in `skipped`: `open-pr <ref>` for a
/// ref under `refs/urzua/pr`, `worktree <path>` for a sibling worktree's tree,
/// and `local` for any local branch or remote-tracking ref.
fn skip_reason(holder: &str) -> String {
    if holder.starts_with("worktree ") {
        holder.to_string()
    } else if holder
        .strip_prefix(new_refs::PR_NAMESPACE)
        .is_some_and(|rest| rest.starts_with('/'))
    {
        format!("open-pr {holder}")
    } else {
        "local".to_string()
    }
}

/// One entry per skipped number and distinct reason, in a fixed order: by
/// number, then open pull requests, worktrees and `local`, then by text. Many
/// local refs holding one number are one `local` entry; `pull_refs.skipped_numbers`
/// keeps the refs themselves.
fn skipped_reasons(skipped: &[(u32, Vec<String>)]) -> Vec<SkippedReason> {
    let rank = |reason: &str| {
        if reason.starts_with("open-pr ") {
            0
        } else if reason.starts_with("worktree ") {
            1
        } else {
            2
        }
    };
    let mut out: Vec<SkippedReason> = skipped
        .iter()
        .flat_map(|(number, holders)| {
            holders.iter().map(|h| SkippedReason {
                number: *number,
                reason: skip_reason(h),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (a.number, rank(&a.reason), &a.reason).cmp(&(b.number, rank(&b.reason), &b.reason))
    });
    out.dedup();
    out
}

/// `(ref name, filenames in `dir`)` for every local branch and remote-tracking
/// ref. One `for-each-ref`, then one `ls-tree` per *distinct commit* (many
/// refs share a tip), which reads only the one directory's tree object --
/// unlike `git log --all --name-only`, which walks all history and cannot say
/// which ref a name came from.
fn other_ref_claims(
    repo_root: &std::path::Path,
    dirs: &[&str],
    type_config: &urzua_core::config::RecordTypeConfig,
    prefixes: &[&str],
) -> Result<Vec<(String, Vec<String>)>, String> {
    let recursive = type_config.walks_beneath();
    let entry = type_config.folder_entry();
    let mut args = vec!["for-each-ref", "--format=%(objectname) %(refname)"];
    args.extend_from_slice(prefixes);
    let refs = urzua_io::git::stdout_in(repo_root, &args)?;
    let mut by_commit: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for line in String::from_utf8_lossy(&refs).lines() {
        let Some((sha, full)) = line.split_once(' ') else {
            continue;
        };
        // `origin/HEAD` is a symbolic alias of another remote ref.
        if full.ends_with("/HEAD") {
            continue;
        }
        let short = full
            .strip_prefix("refs/heads/")
            .or_else(|| full.strip_prefix("refs/remotes/"))
            .unwrap_or(full);
        by_commit
            .entry(sha.to_string())
            .or_default()
            .push(short.to_string());
    }
    let commits: Vec<String> = by_commit.keys().cloned().collect();
    let dir_names: Vec<(String, bool)> = dirs.iter().map(|d| (d.to_string(), recursive)).collect();
    let files_by_commit = urzua_io::files_in_dirs_at_commits(repo_root, &commits, &dir_names)?;
    let mut claims = Vec::new();
    for (sha, names) in by_commit {
        let files: Vec<String> = files_by_commit
            .get(&sha)
            .map(|paths| {
                paths
                    .iter()
                    .map(|p| {
                        let mut parts = p.rsplit('/');
                        let name = parts.next().unwrap_or(p);
                        match (entry, parts.next()) {
                            (Some(entry), Some(folder)) if name == entry => format!("{folder}.md"),
                            _ => name.to_string(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        for name in names {
            claims.push((name, files.clone()));
        }
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(number: u32, holders: &[&str]) -> (u32, Vec<String>) {
        (number, holders.iter().map(|h| h.to_string()).collect())
    }

    #[test]
    fn a_holder_is_classified_as_an_open_pr_a_worktree_or_local() {
        assert_eq!(
            skip_reason("refs/urzua/pr/origin/7"),
            "open-pr refs/urzua/pr/origin/7"
        );
        assert_eq!(skip_reason("worktree /w/side"), "worktree /w/side");
        assert_eq!(skip_reason("other-pr"), "local");
        assert_eq!(skip_reason("origin/main"), "local");
        // A branch that only starts with the namespace's text is not a pull ref.
        assert_eq!(skip_reason("refs/urzua/prx"), "local");
    }

    #[test]
    fn skipped_reasons_are_one_per_number_and_reason_in_a_fixed_order() {
        let got = skipped_reasons(&[
            held(5, &["b-branch", "worktree /w/side", "a-branch"]),
            held(
                2,
                &["refs/urzua/pr/origin/9", "refs/urzua/pr/origin/3", "x"],
            ),
        ]);
        let text: Vec<String> = got
            .iter()
            .map(|s| format!("{} {}", s.number, s.reason))
            .collect();
        assert_eq!(
            text,
            [
                "2 open-pr refs/urzua/pr/origin/3",
                "2 open-pr refs/urzua/pr/origin/9",
                "2 local",
                "5 worktree /w/side",
                "5 local",
            ]
        );
        assert!(skipped_reasons(&[]).is_empty());
    }
}
