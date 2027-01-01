//! Record schema, parsing, and validation rules.
//!
//! Pure: no I/O, no filesystem, no process. Callers read files and hand in
//! content. Validation rules are data where possible, not code — a design
//! independently converged on more than once, after re-diverging when it
//! wasn't.
//!
//! Implements: SPEC-0001, RFC-0001

#![forbid(unsafe_code)]

pub mod authority;
pub mod compact_report;
pub mod config;
pub mod conflicts;
pub mod document_model;
pub mod done_items;
pub mod embodiment_model;
pub mod field_formats;
pub mod field_state;
pub mod field_values;
pub mod fix;
pub mod graph;
pub mod harness;
pub mod header;
pub mod line_edit;
pub mod locator;
pub mod migrate;
pub mod migrate_filenames;
pub mod new_record;
pub mod placeholders;
pub mod pointer_targets;
/// `SPEC-4`'s acceptance suite (`MILE-101`). Test-only: it exercises the
/// engine, it is not part of its surface.
#[cfg(test)]
mod property;
pub mod record;
pub mod refs_snapshot;
pub mod report;
pub mod reverify;
pub mod rules;
pub mod schedule;
pub mod schema_version;
pub mod section;
pub mod status_model;
pub mod supersede;
pub mod supersession;
pub mod values;
pub mod view_model;
pub mod waive;
pub mod waiver;

/// Presence state of a field.
///
/// Blank, placeholder, and pending are three distinct states, not one. Collapsing
/// them is a common, repeated bug class in hand-written record linters —
/// each rediscovered and re-fixed independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum FieldState {
    /// Field absent or empty.
    Blank,
    /// Field holds unedited template text (e.g. `name`, `TBD`, `—`).
    Placeholder,
    /// Field explicitly marks work not yet done.
    Pending,
    /// Field holds a real value.
    Present,
}
