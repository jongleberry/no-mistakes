use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use serde::Deserialize;
use std::collections::BTreeMap;

mod scan;
mod step_comparison;
mod step_sum;
mod yaml;

pub use scan::check_parsed;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_JOB_TIMEOUTS as RULE_ID;

pub use no_mistakes_actions_engine::ids::JOB_TIMEOUTS_DEFAULT_INCLUDE as DEFAULT_INCLUDE;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub max_minutes: Option<u64>,
    pub reject_step_exceeding_job: bool,
    pub reject_job_at_or_above_step_sum: bool,
    pub allow: Vec<AllowEntry>,
    /// Compare `allow` with the merge base of `check --base` and fail when an entry grows.
    pub allow_only_shrinks: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowEntry {
    pub job: String,
    pub max_minutes: Option<u64>,
}

pub struct CompiledOptions {
    pub max_minutes: Option<u64>,
    pub reject_step_exceeding_job: bool,
    pub reject_job_at_or_above_step_sum: bool,
    pub allow: BTreeMap<String, Option<u64>>,
    pub partner_cap: Option<u64>,
    /// Index of the last `allow` item for each job.
    allow_indexes: BTreeMap<String, usize>,
    pub config: ConfigEntries,
}

pub fn compile_options(opts: Options, partner_cap: Option<u64>) -> CompiledOptions {
    let jobs = opts.allow.iter().enumerate();
    let allow_indexes = jobs
        .map(|(index, entry)| (entry.job.clone(), index))
        .collect();
    CompiledOptions {
        allow_indexes,
        config: ConfigEntries::default(),
        max_minutes: opts.max_minutes,
        partner_cap,
        reject_step_exceeding_job: opts.reject_step_exceeding_job,
        reject_job_at_or_above_step_sum: opts.reject_job_at_or_above_step_sum,
        allow: opts
            .allow
            .into_iter()
            .map(|entry| (entry.job, entry.max_minutes))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
