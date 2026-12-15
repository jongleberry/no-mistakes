use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::lock_ordering::directive;
use scan::scan_with_sources;
mod scan;

use no_mistakes_postgres_rules::lock_ordering as evaluator;
pub(crate) use no_mistakes_postgres_rules::lock_ordering::Options;
pub use no_mistakes_postgres_rules::lock_ordering::RULE_ID;
pub(in crate::codebase::rules) struct CompiledOptions {
    paths: super::RuleGlobFilter,
    policy: evaluator::CompiledOptions,
}
super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| compile_options(&rule.try_rule_options()?),
        |compiled, rel| compiled.paths.includes(rel),
        scan_with_sources,
    )
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        paths: super::RuleGlobFilter::new(RULE_ID, &opts.include, &opts.exclude)?,
        policy: evaluator::compile_options(opts)?,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
