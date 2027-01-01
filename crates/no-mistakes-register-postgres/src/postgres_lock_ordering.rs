use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::lock_ordering::directive;
pub(crate) use no_mistakes_postgres_rules::lock_reason::SourceWaiver;
use scan::scan_with_sources;
mod scan;

use no_mistakes_postgres_rules::lock_ordering as evaluator;
pub(crate) use no_mistakes_postgres_rules::lock_ordering::Options;
pub use no_mistakes_postgres_rules::lock_ordering::RULE_ID;
pub(crate) struct CompiledOptions {
    paths: super::RuleGlobFilter,
    policy: evaluator::CompiledOptions,
}
super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| compile_options(&rule.try_rule_options()?),
        |compiled, rel| compiled.paths.includes(rel),
        scan_with_sources,
    )
}

pub(crate) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        paths: super::RuleGlobFilter::new(RULE_ID, &opts.include, &opts.exclude)?,
        policy: evaluator::compile_options(opts)?,
    })
}

#[cfg(test)]
mod tests;

pub(super) fn ordering_input(
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    file: &crate::postgres::EmbeddedSqlFileFacts,
    rule: &str,
    directive: &str,
) -> Result<(std::sync::Arc<str>, Vec<SourceWaiver>), Box<RuleFinding>> {
    use no_mistakes_rule_kernel::source_access::{
        input_failure, read_language_source, unanalyzable_source,
    };
    let gap = |reason| Box::new(unanalyzable_source(root, &file.path, rule, reason));
    let source = read_language_source(sources, &file.path).ok_or_else(|| {
        Box::new(input_failure(
            root,
            &file.path,
            rule,
            "executor source unavailable",
            "restore read access",
        ))
    })?;
    let syntax = prepared
        .ts
        .get(&file.path)
        .and_then(|ts| ts.postgres().lock_reason_syntax.as_ref());
    let waivers =
        no_mistakes_postgres_rules::lock_reason::source_waivers(&source, file, syntax, directive)
            .ok_or_else(|| gap("executor statement boundaries unavailable"))?;
    Ok((source, waivers))
}
