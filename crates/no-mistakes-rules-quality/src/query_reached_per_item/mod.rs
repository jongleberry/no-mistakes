//! Per-item effect analysis over borrowed language sources.
use no_mistakes_rule_kernel::{allow_usage::AllowUsage, file_diagnostics::Unanalyzable};

pub use no_mistakes_rule_kernel::effect_policy::{
    known, Allowance, QueryReachedPerItemOptions as Options, LANGUAGES,
};

pub mod empty_roots;
mod regions;
pub use regions::project_go_directory;
mod resolve;
pub use resolve::project;

pub const RULE_ID: &str = "query-reached-per-item";

pub struct Sink {
    pub kind: String,
    pub module: String,
    pub export: String,
}

pub struct Ctx<'a> {
    pub sinks: &'a [Sink],
    pub message: &'a str,
    pub rule_message: Option<&'a str>,
    pub unanalyzable: Unanalyzable,
    pub allow: &'a [Allowance],
    pub usage: Option<&'a AllowUsage>,
}

#[cfg(test)]
mod tests;
