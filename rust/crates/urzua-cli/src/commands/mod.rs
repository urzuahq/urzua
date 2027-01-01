//! One module per command: each owns its own logic and its own
//! `Report`-implementing type(s), next to the function that builds them.

mod at_ref;
pub mod board;
mod board_assets;
mod board_declared;
mod board_page;
mod board_server;
mod board_shell;
pub mod check;
pub(crate) mod config_lines;
pub mod describe;
pub mod doctor;
mod doctor_pr_identity;
pub(crate) mod evidence_log;
pub mod explain;
pub mod explain_types;
pub mod export;
pub mod fix;
pub(crate) mod fix_conflicts;
pub(crate) mod fix_from_commit;
pub(crate) mod fix_pin;
pub(crate) mod gate_statuses;
pub mod graph;
pub mod hooks;
pub mod hooks_verify;
pub mod index;
pub mod init;
mod init_add;
pub mod init_greenfield;
mod init_statuses;
#[cfg(test)]
mod judged_corpus;
pub mod mcp;
mod merge_pins;
pub mod migrate;
pub mod migrate_filenames;
pub mod new;
mod new_refs;
mod page_file;
pub mod refs;
pub mod reverify;
pub mod roadmap;
mod roadmap_page;
pub mod rules;
pub mod supersede;
pub mod waive;
