//! `github-actions-step-timeouts` evaluation on caller-provided workflow YAML.
//! Callers own file selection, `SourceStore` reads, config option validation,
//! suppression, and missing-allow-file checks.

pub mod dynamic;
pub mod options;
pub mod scan;
pub mod steps;
pub mod yaml;

pub use options::{
    compile_options, family_of, ActionCapEntry, AllowEntry, CompiledOptions, Options, UsesMatch,
};
pub use scan::{append_duplicate_allows, check_parsed, duplicate_allow};

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_STEP_TIMEOUTS as RULE_ID;

pub const DEFAULT_INCLUDE: &[&str] = &[".github/workflows/**/*.yml", ".github/workflows/**/*.yaml"];

pub const GITHUB_MAX_MINUTES: u64 = 360;

pub fn selector_file(key: &str) -> Option<&str> {
    key.rsplit_once('#')
        .filter(|(_, step)| !step.is_empty())
        .and_then(|(file_and_job, _)| file_and_job.rsplit_once('#'))
        .filter(|(file, job)| {
            !job.is_empty() && (file.ends_with(".yml") || file.ends_with(".yaml"))
        })
        .map(|(file, _)| file)
}

#[cfg(test)]
mod tests;
