use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

mod scan;
mod step_comparison;
mod step_sum;
mod yaml;

pub use scan::check_parsed;

pub const RULE_ID: &str = "github-actions-job-timeouts";

pub const DEFAULT_INCLUDE: &[&str] = &[".github/workflows/**/*.yml", ".github/workflows/**/*.yaml"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub max_minutes: Option<u64>,
    pub reject_step_exceeding_job: bool,
    pub reject_job_at_or_above_step_sum: bool,
    pub allow: Vec<AllowEntry>,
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
    pub allow_entries: Vec<String>,
    pub usage: AllowUsage,
    pub analysis_incomplete: AtomicBool,
    pub partner_cap: Option<u64>,
}

pub fn compile_options(opts: Options, partner_cap: Option<u64>) -> CompiledOptions {
    let allow_entries = opts
        .allow
        .iter()
        .map(|entry| entry.job.clone())
        .collect::<Vec<_>>();
    let usage = AllowUsage::new(allow_entries.len());
    CompiledOptions {
        max_minutes: opts.max_minutes,
        partner_cap,
        reject_step_exceeding_job: opts.reject_step_exceeding_job,
        reject_job_at_or_above_step_sum: opts.reject_job_at_or_above_step_sum,
        allow: opts
            .allow
            .into_iter()
            .map(|entry| (entry.job, entry.max_minutes))
            .collect(),
        allow_entries,
        usage,
        analysis_incomplete: AtomicBool::new(false),
    }
}

#[cfg(test)]
mod tests;
