use super::path_filter::GlobMatcher;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::postgres::embedded_profile_for_rule;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_engine::unmatched_executors::ExecutorMatches;
use no_mistakes_postgres_rules::unmatched_executors;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    include: Vec<String>,
    test_globs: Vec<String>,
    helper_roots: Vec<String>,
    exclude: Vec<String>,
    import_specifier: Option<String>,
    report_unmatched_executor_names: bool,
}
pub(crate) fn is_requested(config: &NoMistakesConfig, rule_id: &str) -> Result<bool> {
    for rule in config.rule_applications(rule_id) {
        if rule
            .try_rule_options::<Options>()?
            .report_unmatched_executor_names
        {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Report configured names absent from all selected imports and from the
/// call targets and type names of every selected C# and Swift file.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    rule_id: &str,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    if !is_requested(config, rule_id)? {
        return Ok(Vec::new());
    }
    let standalone;
    let facts = match facts {
        Some(facts) => facts,
        None => {
            let profiles = no_mistakes_core::codebase::postgres::configured_embedded_sql_options(
                config,
                &[rule_id],
            )?;
            standalone = no_mistakes_core::codebase::postgres::prepare_embedded_sql_facts(
                root,
                all_files,
                Arc::clone(sources),
                profiles,
                Vec::new(),
            );
            &standalone
        }
    };
    let config_file = super::configured_root::config_rel(root, all_files);
    let mut findings = Vec::new();
    // Partial dispatch omits skipped query sites. Restore them only for the
    // absence check, with the same project and application filters as imports.
    let skipped = sources.skipped_sources();
    'applications: for rule in config.rule_applications(rule_id) {
        let mut opts: Options = rule.try_rule_options()?;
        if rule_id == "postgres-no-test-state-mutation" {
            opts.include = opts
                .test_globs
                .iter()
                .chain(&opts.helper_roots)
                .cloned()
                .collect();
        }
        if !opts.report_unmatched_executor_names {
            continue;
        }
        let include = GlobMatcher::new(&opts.include, &format!("{rule_id} include"))?;
        let exclude = GlobMatcher::new(&opts.exclude, &format!("{rule_id} exclude"))?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = skipped
            .keys()
            .chain(all_files)
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let profile = embedded_profile_for_rule(rule)?;
        let mut matched = ExecutorMatches::default();
        for path in files.iter().filter(|path| {
            let rel = relative_slash_path(root, path);
            (no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                || matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("cs" | "swift")
                ))
                && (include.is_empty() || include.is_match(&rel))
                && (exclude.is_empty() || !exclude.is_match(&rel))
        }) {
            if skipped.contains_key(path) {
                continue 'applications;
            }
            let Ok(file) = facts.embedded_sql(path, &profile) else {
                continue;
            };
            matched.record(file);
        }
        let mut app_findings = unmatched_executors::check(
            rule_id,
            &config_file,
            opts.import_specifier.as_deref().unwrap_or_default(),
            &profile,
            &matched,
        );
        if super::entry_messages::applies_entry_message_itself(rule_id) {
            for finding in &mut app_findings {
                finding.message = rule.with_message(std::mem::take(&mut finding.message));
            }
        }
        findings.extend(app_findings);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}
#[cfg(test)]
mod tests;
