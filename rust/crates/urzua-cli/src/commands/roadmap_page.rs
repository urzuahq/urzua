//! The HTML page of `urzua roadmap --format html`: the waves, the ready set by
//! group, the critical path, and what waits on what, drawn from the computed
//! roadmap. Fixed style, no script, no external address; every value read from
//! a record goes through `esc`.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use urzua_core::rules::{Roadmap, RoadmapGroup, RoadmapRecord};

use super::board_assets::STYLE;
use super::board_page::{csp_hash, esc};
use super::board_shell::{favicon, mark};

const EXTRA_STYLE: &str = r#"
.rm { max-width: 72rem; margin: 0 auto; padding: var(--s4); }
.rmhead { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s4); padding: var(--s3) var(--s4); background: var(--card); border-bottom: 1px solid var(--border); }
.rmhead .brand svg { height: 18px; width: auto; display: block; }
.rmsec { margin: var(--s5) 0; }
.rmsec h3 { font-size: 13px; margin: var(--s4) 0 var(--s2); }
.rmt { width: 100%; border-collapse: collapse; background: var(--card); border: 1px solid var(--border); }
.rmt th, .rmt td { text-align: left; padding: 5px var(--s3); border-bottom: 1px solid var(--border); vertical-align: top; }
.rmt th { font-weight: 500; color: var(--muted); font-size: 11px; text-transform: uppercase; letter-spacing: .06em; }
.rmt td.id { font-family: var(--mono); white-space: nowrap; }
.late { color: var(--red); font-weight: 600; }
.rmt tr.islate td { background: var(--raised); }
.rmn { color: var(--muted); }
"#;

pub(super) struct Facts<'a> {
    pub roadmap: &'a Roadmap,
    pub titles: HashMap<String, String>,
    pub past_target: HashSet<String>,
    pub today: &'a str,
    pub generated: &'a str,
    pub served: bool,
}

fn cell(value: &Option<Option<String>>) -> String {
    match value {
        Some(Some(v)) => esc(v),
        Some(None) | None => "<span class=\"rmn\">&ndash;</span>".to_string(),
    }
}

fn row(f: &Facts<'_>, id: &str) -> String {
    let Some(rec) = f
        .roadmap
        .records
        .0
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, r)| r)
    else {
        return format!(
            "<tr><td class=\"id\">{}</td><td colspan=\"5\"></td></tr>\n",
            esc(id)
        );
    };
    let late = f.past_target.contains(id);
    let target = match (&rec.target, late) {
        (Some(Some(v)), true) => format!("{} <span class=\"late\">past target</span>", esc(v)),
        (t, _) => cell(t),
    };
    format!(
        "<tr{}><td class=\"id\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
        if late { " class=\"islate\" data-late=\"true\"" } else { "" },
        esc(id),
        esc(f.titles.get(id).map_or("", String::as_str)),
        rec.status.as_deref().map_or_else(|| "<span class=\"rmn\">not stated</span>".to_string(), esc),
        cell(&rec.priority),
        target,
        cell(&rec.estimate),
    )
}

const HEAD_ROW: &str = "<thead><tr><th>Record</th><th>Title</th><th>Status</th><th>Priority</th><th>Target</th><th>Estimate</th></tr></thead>\n";

fn table<'a>(f: &Facts<'_>, ids: impl IntoIterator<Item = &'a String>) -> String {
    let mut out = format!("<table class=\"rmt\">\n{HEAD_ROW}<tbody>\n");
    for id in ids {
        out.push_str(&row(f, id));
    }
    out.push_str("</tbody></table>\n");
    out
}

fn group(f: &Facts<'_>, g: &RoadmapGroup, depth: usize) -> String {
    let value = g.value.as_deref().map_or("(unset)".to_string(), esc);
    let level = (depth + 3).min(6);
    let mut out = format!("<h{level}>{}: {value}</h{level}>\n", esc(&g.field));
    if let Some(inner) = &g.groups {
        for g in inner {
            out.push_str(&group(f, g, depth + 1));
        }
    }
    if let Some(ids) = &g.records {
        out.push_str(&table(f, ids));
    }
    out
}

fn blocked(f: &Facts<'_>) -> String {
    let rows: Vec<(&String, &RoadmapRecord)> = f
        .roadmap
        .records
        .0
        .iter()
        .filter(|(_, r)| r.blocked)
        .map(|(id, r)| (id, r))
        .collect();
    if rows.is_empty() {
        return "<p class=\"rmn\">No record is blocked.</p>\n".to_string();
    }
    let mut out = String::from(
        "<table class=\"rmt\">\n<thead><tr><th>Record</th><th>Title</th><th>Waits on</th></tr></thead>\n<tbody>\n",
    );
    for (id, r) in rows {
        let _ = writeln!(
            out,
            "<tr><td class=\"id\">{}</td><td>{}</td><td>{}</td></tr>",
            esc(id),
            esc(f.titles.get(id.as_str()).map_or("", String::as_str)),
            esc(&r.blocked_by.join(", "))
        );
    }
    out.push_str("</tbody></table>\n");
    out
}

fn page_head(f: &Facts<'_>) -> String {
    let style = format!("{STYLE}{EXTRA_STYLE}");
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src {}; img-src data:; base-uri 'none'; form-action 'none'\">\n\
<title>urzua roadmap</title>\n<link rel=\"icon\" href=\"{}\">\n<style>{style}</style>\n</head>\n<body>\n",
        csp_hash(&style),
        favicon()
    );
    let when = match f.served {
        true => format!("served, generated {}", esc(f.generated)),
        false => format!("static file, generated {}", esc(f.generated)),
    };
    let _ = write!(
        out,
        "<header class=\"rmhead\"><span class=\"brand\">{}<b>urzua</b><span class=\"sub\">roadmap</span></span><span class=\"meta\">{when} &middot; today {}</span></header>\n<main class=\"rm\">\n",
        mark(),
        esc(f.today)
    );
    out
}

fn ordered_sections(f: &Facts<'_>, out: &mut String) {
    let r = f.roadmap;
    let _ = writeln!(
        out,
        "<p class=\"note\">Sequencing pairs: {}. {} records, {} waves, {} ready.</p>",
        esc(&r.pairs.join(", ")),
        r.records.0.len(),
        r.waves.len(),
        r.ready.len()
    );
    if let Some(repositories) = &r.repositories {
        out.push_str("<p class=\"note\">Repositories:</p>\n<ul class=\"repos\">\n");
        for p in repositories {
            let prefix = format!("{}: ", p.name);
            let _ = write!(
                out,
                "<li class=\"repo\"><code>{}</code> ({} records read, {} open)",
                esc(&p.name),
                p.records_examined,
                p.open_work
            );
            for n in r.notes.iter().filter(|n| n.message.starts_with(&prefix)) {
                let _ = write!(
                    out,
                    "<br><span class=\"rmn\">{}</span>",
                    esc(&n.message[prefix.len()..])
                );
            }
            out.push_str("</li>\n");
        }
        out.push_str("</ul>\n");
    }
    out.push_str("<section class=\"rmsec\"><h2>Waves</h2>\n");
    if r.waves.is_empty() {
        out.push_str("<p class=\"rmn\">No open work to order.</p>\n");
    }
    for (n, wave) in r.waves.iter().enumerate() {
        let _ = writeln!(out, "<h3>Wave {n}</h3>");
        out.push_str(&table(f, wave));
    }
    out.push_str("</section>\n<section class=\"rmsec\"><h2>Ready</h2>\n");
    if r.groups.is_empty() {
        out.push_str(&table(f, &r.ready));
    }
    for g in &r.groups {
        out.push_str(&group(f, g, 0));
    }
    if r.ready.is_empty() {
        out.push_str("<p class=\"rmn\">Nothing is ready.</p>\n");
    }
    out.push_str("</section>\n<section class=\"rmsec\"><h2>Critical path</h2>\n");
    if r.critical_path.is_empty() {
        out.push_str("<p class=\"rmn\">No critical path.</p>\n");
    } else {
        out.push_str(&table(f, &r.critical_path));
    }
    out.push_str("</section>\n<section class=\"rmsec\"><h2>Blocked</h2>\n");
    out.push_str(&blocked(f));
    out.push_str("</section>\n");
    needs_replan_section(f, out);
}

fn needs_replan_section(f: &Facts<'_>, out: &mut String) {
    let r = f.roadmap;
    if !r.needs_replan.is_empty() {
        out.push_str("<section class=\"rmsec\"><h2>Kept out of the order</h2>\n<ul>\n");
        for n in &r.needs_replan {
            let via = n
                .via
                .as_deref()
                .map_or(String::new(), |v| format!(" via {}", esc(v)));
            let _ = writeln!(
                out,
                "<li><code>{}</code>: {}{via}</li>",
                esc(&n.record),
                esc(&serde_json::to_value(n.reason)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default())
            );
        }
        out.push_str("</ul></section>\n");
    }
}

pub(super) fn render(f: &Facts<'_>) -> String {
    let r = f.roadmap;
    let mut out = page_head(f);
    if r.pairs.is_empty() {
        out.push_str("<section class=\"rmsec\"><h2>No roadmap</h2>\n<p>This repository declares no <code>roadmap.pairs</code>, so there is no order of work to show.</p>\n</section>\n");
    } else {
        ordered_sections(f, &mut out);
    }
    if !r.notes.is_empty() {
        out.push_str("<section class=\"rmsec\"><h2>Notes</h2>\n<ul>\n");
        for n in &r.notes {
            let _ = writeln!(out, "<li>{}</li>", esc(&n.message));
        }
        out.push_str("</ul></section>\n");
    }
    out.push_str("</main>\n</body>\n</html>\n");
    out
}
