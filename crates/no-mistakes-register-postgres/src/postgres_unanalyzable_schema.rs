//! Diagnostics for migration chunks dropped by lenient PostgreSQL parsing, and for statements
//! that leave the index of a foreign key or the validation of a constraint undecided.
use super::path_filter::{retain_scoped, RulePathFilter};
use super::selected_rule_files;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::{postgres::postgres_sql_paths, ts_source::relative_slash_path};
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde::Deserialize;
use std::path::{Path, PathBuf};

use no_mistakes_postgres_rules::unanalyzable_schema::append_diagnostics;
pub use no_mistakes_postgres_rules::unanalyzable_schema::{parse_gap, PARSE_DIRECTIVE, RULE_IDS};

mod history;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ScopeOptions {
    use_schema_catalog: bool,
    schema_catalog_path: String,
    advise_narrower_partial_twins: bool,
    sql_include: Vec<String>,
    sql_include_locked: bool,
    include: Vec<String>,
    exclude: Vec<String>,
}
pub fn diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
) -> Result<AnalysisDiagnostics> {
    let mut ids = RULE_IDS.to_vec();
    ids.push(super::postgres_table_shape::RULE_ID);
    diagnostics_for_ids(root, config, files, facts, &ids, false)
}
#[doc(hidden)]
pub fn diagnostics_for_rule(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<AnalysisDiagnostics> {
    if rule_id != super::postgres_table_shape::RULE_ID && !RULE_IDS.contains(&rule_id) {
        return Ok(AnalysisDiagnostics::default());
    }
    // Standalone callers fail on unreadable SQL; prepared aggregate scans tolerate recorded errors.
    diagnostics_for_ids(
        root,
        config,
        files,
        facts,
        &[rule_id],
        rule_id == "postgres-idempotent-insert",
    )
}

fn diagnostics_for_ids(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
    rule_ids: &[&str],
    strict_read_errors: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule_id in rule_ids {
        if !super::rule_enabled(config, rule_id) {
            continue;
        }
        for rule in config.rule_applications(rule_id) {
            if *rule_id == "postgres-table-shape" && !crate::postgres_table_shape::source_mode(rule)
            {
                continue;
            }
            let policy =
                if rule.delegate_sql_gaps && *rule_id == "postgres-no-generated-column-writes" {
                    Unanalyzable::Ignore
                } else {
                    config.effective_rule_analysis(rule)?.unanalyzable
                };
            if policy == Unanalyzable::Ignore && !strict_read_errors {
                continue;
            }
            let options: ScopeOptions = rule.try_rule_options()?;
            let catalog_mode =
                *rule_id == super::postgres_redundant_index::RULE_ID && options.use_schema_catalog;
            if catalog_mode
                && !(options.advise_narrower_partial_twins
                    && RulePathFilter::matches_path(
                        root,
                        config,
                        rule,
                        &options.schema_catalog_path,
                    )?)
            {
                continue;
            }
            let mut selected = selected_rule_files(root, config, rule, files)?;
            if matches!(
                *rule_id,
                "postgres-idempotent-insert" | "postgres-sql-statement-policy"
            ) {
                retain_scoped(
                    root,
                    rule_id,
                    &options.include,
                    &options.exclude,
                    &mut selected,
                )?;
            }
            let schema = super::schema_options(&options.sql_include, options.sql_include_locked);
            let paths = postgres_sql_paths(root, &selected, &schema)?;
            let explicit_policy = rule.options.get("unanalyzable").is_some()
                || rule.options.get("unanalyzableSql").is_some()
                || config.unanalyzable.is_some()
                || config.unanalyzable_sql.is_some();
            let tolerate = catalog_mode
                || (!strict_read_errors
                    && matches!(
                        *rule_id,
                        "postgres-idempotent-insert"
                            | "postgres-no-generated-column-writes"
                            | "postgres-table-shape"
                    ));
            append_rule(
                root,
                rule_id,
                (policy, explicit_policy),
                &paths,
                facts,
                &mut output,
                tolerate,
            )?;
            let gap_policy = if explicit_policy {
                policy
            } else {
                Unanalyzable::Advise
            };
            for gap in history::gaps(root, rule, &paths, facts)? {
                output.unanalyzable(gap_policy, gap);
            }
        }
    }
    output.findings.sort();
    output.advisories.sort();
    Ok(output)
}

fn append_rule(
    root: &Path,
    rule_id: &str,
    policy: (Unanalyzable, bool),
    paths: &[PathBuf],
    facts: &CheckFactMap,
    output: &mut AnalysisDiagnostics,
    tolerate_source_failure: bool,
) -> Result<()> {
    let (policy, explicit_policy) = policy;
    let applied = if rule_id == super::postgres_generated_column_predicates::RULE_ID {
        let schema = paths
            .iter()
            .map(|path| facts.postgres_schema_file(path))
            .collect::<Result<Vec<_>>>()?;
        no_mistakes_postgres_rules::generated_column_predicates::applied_moves(&schema)
    } else {
        Default::default()
    };
    for path in paths {
        let file = if tolerate_source_failure {
            // These scans tolerate recorded source failures but still reject missing fact demand.
            let Some(file) = facts.postgres_readable_schema(path)? else {
                continue;
            };
            file
        } else {
            facts.postgres_schema_file(path)?
        };
        let rel = relative_slash_path(root, path);
        append_diagnostics(
            file,
            &rel,
            rule_id,
            policy,
            explicit_policy,
            output,
            applied.get(path.as_path()),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
