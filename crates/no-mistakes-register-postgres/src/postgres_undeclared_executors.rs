//! Missing executor configuration is an abstention, never proof of execution.
use super::RuleGlobFilter;
use crate::postgres::{sql_identifier_syntax::Input, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_postgres_engine::embedded::undeclared::uncovered_receivers;
use no_mistakes_postgres_rules::undeclared_executors::evaluate;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Options {
    include: Vec<String>,
    test_globs: Vec<String>,
    helper_roots: Vec<String>,
    exclude: Vec<String>,
    import_specifier: Option<String>,
    executor_names: Vec<String>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    executor_factory_names: Vec<String>,
    executor_type_names: Vec<String>,
    trusted_sql_tags: Vec<crate::postgres::TrustedSqlTag>,
    sql_literal_helpers: Vec<String>,
}

/// Borrow the existing request fact map, with each application's normal scope.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    rule_id: &str,
    files: &[PathBuf],
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for (index, rule) in config.rule_applications(rule_id).into_iter().enumerate() {
        let analysis = config.effective_rule_analysis(rule)?;
        let policy = analysis.unanalyzable;
        if policy == Unanalyzable::Ignore && !facts.wants_sql_verdicts() {
            continue;
        }
        let mut opts: Options = rule.try_rule_options()?;
        if rule_id == "postgres-no-test-state-mutation" {
            opts.include = opts
                .test_globs
                .iter()
                .chain(&opts.helper_roots)
                .cloned()
                .collect();
        }
        let Some(specifier) = opts.import_specifier.filter(|value| !value.is_empty()) else {
            // An unscoped/disabled profile cannot prove a configured-module type.
            continue;
        };
        let paths = RuleGlobFilter::new(rule_id, &opts.include, &opts.exclude)?;
        let profile = EmbeddedSqlOptions::configured(&specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags)
            .with_sql_literal_helpers(if rule_id == "postgres-require-query-annotation" {
                &opts.sql_literal_helpers
            } else {
                &[]
            });
        let view = facts.for_sql_application(index, rule.name.as_deref());
        let context = view
            .as_ref()
            .map_or(facts as &dyn SqlFactContext, |view| view);
        for path in super::selected_rule_files(root, config, rule, files)? {
            let rel = relative_slash_path(root, &path);
            if !no_mistakes_core::codebase::dependencies::extract::is_indexable(&path)
                || !paths.includes(&rel)
            {
                continue;
            }
            // The owning rule has already applied its read/parse-error policy.
            // An unavailable file supplies no imported receiver identity.
            let Ok(file) = facts.embedded_sql(&path, &profile) else {
                continue;
            };
            // Only canonical low SQL obligations replace these fallback rows.
            let low = analysis.effort == no_mistakes_core::config::v2::Effort::Low
                && matches!(
                    rule_id,
                    "postgres-no-offset"
                        | "postgres-no-mutable-sql-registry"
                        | "postgres-no-unbounded-sql-identifier"
                        | "postgres-no-transformed-uuid-predicates"
                );
            let covered = facts
                .ts
                .get(&path)
                .filter(|_| low)
                .and_then(|file| {
                    file.postgres()
                        .sql_identifier_syntax
                        .profiles
                        .iter()
                        .find(|(selected, _)| selected == &profile)
                })
                .into_iter()
                .flat_map(|(_, calls)| calls.iter())
                .filter(|call| matches!(call.input, Input::Unknown))
                .map(|call| call.span);
            for call in uncovered_receivers(&file.undeclared_executor_types, covered) {
                let diagnostic = evaluate(call);
                if context.wants_sql_verdicts() {
                    context.record_sql_verdict(diagnostic.verdict(
                        rule_id,
                        &rel,
                        &profile,
                        policy == Unanalyzable::Advise,
                    ));
                }
                if policy == Unanalyzable::Report {
                    let mut item = diagnostic.finding(rule_id, &rel);
                    if super::entry_messages::applies_entry_message_itself(rule_id) {
                        item.message = rule.with_message(item.message);
                    }
                    findings.push(item);
                }
            }
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(test)]
mod tests;
