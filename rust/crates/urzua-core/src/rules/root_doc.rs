use super::*;
use std::path::Component;

/// `document.resolution` (`MILE-37`): a record id cited in a declared root
/// document, and a relative markdown link in it, resolve.
///
/// `pointer.resolution` and `citation.resolution` read records only, so no
/// rule notices a `README.md` that cites a renumbered ADR or links to a renamed
/// record file. The `documents` option names the files to read (exact
/// repository paths, not prefixes); each is read as prose outside fenced code:
///
/// - an identifier carrying a declared type prefix is a citation, resolved
///   against the record index as `citation.resolution` resolves it, with its
///   `external_ids` option;
/// - an inline or reference-definition link whose destination is a relative
///   path is resolved against the document's own directory and must name a
///   tracked file present on disk, or a directory holding one. A destination
///   with a scheme, an absolute path or only a fragment names nothing in the
///   repository and is not read; the fragment and query of the rest are
///   dropped, so a heading is never judged.
///
/// The population is the citations and links read, plus one unreadable
/// candidate for a declared document that is present but not text (not UTF-8,
/// or a symlink, which is never followed). A citation matching `external_ids`
/// is eligible and unexamined, as in `citation.resolution`. A declared document
/// that is not tracked and present is itself a finding, since a document that
/// was not read reads exactly like a clean one. Absolute `/…` links and HTML
/// `<a href>` or `<img src>` are not read.
pub fn document_resolution(
    sources: &BackPointerSources,
    config: &Config,
    config_path: &std::path::Path,
    (index, present): (&RecordIndex, &dyn Fn(&std::path::Path) -> bool),
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_DOCUMENT_RESOLUTION;
    let prefixes = declared_prefixes(config);
    let external: Vec<ExternalId> = config
        .rules
        .get(RULE_ID)
        .and_then(|s| s.external_ids.as_ref())
        .into_iter()
        .flatten()
        .filter_map(|e| parse_external_id(e, &prefixes).ok())
        .collect();

    let mut candidates = Vec::new();
    for file in &sources.files {
        let Some(text) = &file.content else {
            candidates.push(Candidate::Unread);
            continue;
        };
        for (line, id) in cited_prose_identifiers(text, None, &prefixes) {
            candidates.push(Candidate::Read(Reference::Citation(&file.path, line, id)));
        }
        for (line, target) in markdown_link_targets_at(text) {
            candidates.push(Candidate::Read(Reference::Link(&file.path, line, target)));
        }
    }

    let mut findings = Vec::new();
    let population = census(PopulationUnit::Citation, candidates, |candidate| {
        let Candidate::Read(reference) = candidate else {
            return Outcome::Unreadable;
        };
        // Eligible and unexamined, as `citation.resolution` counts one.
        if matches!(reference, Reference::Citation(_, _, id) if external.iter().any(|e| e.matches(id)))
        {
            return Outcome::Absent;
        }
        findings.extend(unresolved(reference, (index, present)));
        Outcome::Examined
    });
    findings.extend(missing_documents(sources, config_path));

    (
        RuleExecution::ran(RULE_ID, population, Vec::new()),
        findings,
    )
}

/// One citation or link read from a document, with its 1-indexed line.
enum Reference<'a> {
    Citation(&'a std::path::Path, usize, String),
    Link(&'a std::path::Path, usize, String),
}

/// A reference read from a document, or a document present but not readable
/// as text.
enum Candidate<'a> {
    Unread,
    Read(Reference<'a>),
}

/// What a reference resolves against: the record index and whether a
/// repository path is present.
type Resolve<'a> = (&'a RecordIndex<'a>, &'a dyn Fn(&std::path::Path) -> bool);

/// The finding for `reference`, when it resolves to nothing.
fn unresolved(reference: &Reference, (index, present): Resolve) -> Option<Finding> {
    let (path, line, variant, message) = match reference {
        Reference::Citation(path, line, id) => {
            if index.contains_key(&crate::values::RecordId::new(id)) {
                return None;
            }
            (
                path,
                line,
                "document-citation-unresolved",
                format!("{id} is cited but resolves to no record"),
            )
        }
        Reference::Link(path, line, target) => {
            // The repository root is no tracked path and is always there.
            let resolved =
                link_path(path, target).is_some_and(|p| p.as_os_str().is_empty() || present(&p));
            if resolved {
                return None;
            }
            (
                path,
                line,
                "document-link-unresolved",
                format!("link to {target} resolves to no tracked file or directory"),
            )
        }
    };
    Some(
        Finding::new(
            RULE_DOCUMENT_RESOLUTION,
            FindingSeverity::Error,
            path.to_path_buf(),
            ActionSource::new(variant),
            message,
        )
        .at(*line),
    )
}

/// One finding per declared document that was not read: not tracked, or not on
/// disk.
fn missing_documents(sources: &BackPointerSources, config_path: &std::path::Path) -> Vec<Finding> {
    sources
        .back_pointer_paths
        .iter()
        .filter(|entry| {
            !sources
                .files
                .iter()
                .any(|f| f.path == std::path::Path::new(entry.as_str()))
        })
        .map(|entry| {
            Finding::new(
                RULE_DOCUMENT_RESOLUTION,
                FindingSeverity::Error,
                PathBuf::from(entry),
                ActionSource::new("document-missing")
                    .file(config_path)
                    .key_path(["rules", RULE_DOCUMENT_RESOLUTION, "documents"]),
                format!(
                    "document '{entry}' is not a tracked file present on disk, so nothing in it was checked; remove the entry or correct the path"
                ),
            )
        })
        .collect()
}

/// The repository path a link destination `target` in `document` names, or
/// `None` when it climbs out of the repository.
fn link_path(document: &std::path::Path, target: &str) -> Option<PathBuf> {
    let mut parts: Vec<std::ffi::OsString> = document
        .parent()
        .into_iter()
        .flat_map(|p| p.components())
        .map(|c| c.as_os_str().to_os_string())
        .collect();
    for component in std::path::Path::new(target).components() {
        match component {
            Component::Normal(name) => parts.push(name.to_os_string()),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_link_resolves_against_the_documents_directory_and_never_out_of_the_repository() {
        let at = |doc: &str, target: &str| link_path(Path::new(doc), target);
        assert_eq!(at("README.md", "docs/a.md"), Some("docs/a.md".into()));
        assert_eq!(at("docs/g/i.md", "../a/b.md"), Some("docs/a/b.md".into()));
        assert_eq!(at("docs/g/i.md", "./x.md"), Some("docs/g/x.md".into()));
        assert_eq!(at("README.md", "../x.md"), None);
        assert_eq!(at("docs/i.md", "../../x.md"), None);
        assert_eq!(at("docs/a.md", ".."), Some("".into()));
        assert_eq!(at("README.md", ".."), None);
    }
}
