use crate::postgres::sql_identifier_syntax::plan::SqlIdentifierScan;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_engine::executor_warnings::{append_warnings, calls, omitted_names};
use rayon::prelude::*;
use serde::Deserialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub use no_mistakes_core::codebase::postgres_analysis::executor_warning_scan::ExecutorWarningScan;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    import_specifier: Option<String>,
    executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    include: Vec<String>,
    exclude: Vec<String>,
    test_globs: Vec<String>,
    helper_roots: Vec<String>,
}

#[doc(hidden)]
pub fn configure_executor_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut CheckFactPlan,
) -> Result<()> {
    let mut scans = Vec::new();
    for (index, rule) in config.rules.iter().enumerate().filter(|(_, rule)| {
        rule.enabled
            && config.rule_has_effective_target(rule)
            && no_mistakes_core::config::v2::schema::postgres_executors::ALL_RULE_IDS
                .contains(&rule.rule.as_str())
    }) {
        let options: Options = rule.try_rule_options()?;
        let import_specifier = options.import_specifier.unwrap_or_default();
        let exclusions = options.exclude_executor_names;
        let omitted = omitted_names(&import_specifier, options.executor_names, &exclusions);
        if omitted.is_empty() {
            continue;
        }
        let include = if rule.rule == "postgres-no-test-state-mutation" {
            options
                .test_globs
                .into_iter()
                .chain(options.helper_roots)
                .collect()
        } else {
            options.include
        };
        let label = if rule.projects.is_empty() {
            rule.name.as_deref().unwrap_or(&rule.rule).to_string()
        } else {
            format!("{} (projects: {})", rule.rule, rule.projects.join(", "))
        };
        scans.push(ExecutorWarningScan {
            scan: SqlIdentifierScan::new(root, config, rule, index, &include, &options.exclude)?,
            label,
            import_specifier,
            omitted,
            exclusions,
        });
    }
    plan.postgres_executor_warning_scans = Arc::new(scans);
    Ok(())
}

#[doc(hidden)]
pub fn executor_config_warnings(root: &Path, facts: &CheckFactMap) -> Vec<String> {
    let mut warnings = Vec::new();
    for scan in facts.postgres_executor_warning_scans.iter() {
        let complete = AtomicBool::new(true);
        let examples = facts
            .files()
            .par_iter()
            .filter(|path| scan.includes(root, path))
            .filter_map(|path| {
                let file = facts.ts.get(path)?;
                // Omitted calls are positive evidence. An unused exclusion
                // needs every selected source to have been analyzed.
                if file.parse_error.is_some() {
                    complete.store(false, Ordering::Relaxed);
                }
                let module = file.ts.module_bindings.as_deref()?;
                let calls = calls::omitted_calls(
                    module,
                    &file.ts.call_sites,
                    &scan.import_specifier,
                    &scan.omitted,
                );
                let relative =
                    no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
                Some(
                    calls
                        .into_iter()
                        .map(|(name, line)| (name, (relative.clone(), line)))
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect::<Vec<_>>();
        append_warnings(
            &mut warnings,
            &scan.label,
            &scan.import_specifier,
            &scan.exclusions,
            examples,
            complete.into_inner(),
        );
    }
    warnings.sort();
    warnings.dedup();
    warnings
}

#[cfg(test)]
mod tests;
