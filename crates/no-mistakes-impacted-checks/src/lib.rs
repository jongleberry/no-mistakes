//! Pure command selection, target batching, deduplication, and rendering for
//! `no-mistakes impacted-checks`.

#![deny(clippy::redundant_clone)]

pub mod generic;
pub mod glob;
pub mod prepared;
pub mod render;
pub mod test_checks;
pub mod types;

pub use generic::{
    dedupe_checks, dedupe_warnings, generic_checks, generic_checks_with_task_inputs,
    merge_generic_checks,
};
pub use glob::{build_globset, normalize_glob};
pub use prepared::PreparedGenericChecks;
pub use render::{render, shell_quote, RenderFormat};
pub use test_checks::{
    append_test_checks, append_test_checks_with_budget, split_runner_file_arg,
    MAX_GROUPED_COMMAND_CHARS,
};
pub use types::{
    empty_result, CheckCommand, CheckKind, ImpactedChecksEmptyResult, ImpactedChecksReport,
    ImpactedChecksSkill, ImpactedChecksTiming, SelectedTestTarget, TestTarget, WarningRecord,
};
