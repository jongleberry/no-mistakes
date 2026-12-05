//! Diagnostics for migration chunks dropped by lenient PostgreSQL parsing.
use super::path_filter::{retain_scoped, RulePathFilter};
use super::selected_rule_files;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::{postgres::postgres_sql_paths, ts_source::relative_slash_path};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod statements;

/// Rules that consume migration facts from the lenient SQL parser. Catalog
/// snapshot rules load JSONC and cannot contain a synthetic SQL marker.
pub const RULE_IDS: &[&str] = &[
    "postgres-constraint-validate",
    "postgres-fk-index",
    "postgres-generated-column-predicates",
    "postgres-idempotent-insert",
    "postgres-identifier-length",
    "postgres-no-add-column",
    "postgres-no-generated-column-writes",
    "postgres-redundant-index",
    "postgres-require-fk-on-delete",
    "postgres-require-named-constraints",
    "postgres-sql-statement-policy",
];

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
    diagnostics_for_ids(root, config, files, facts, RULE_IDS, false)
}
pub(crate) fn diagnostics_for_rule(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<AnalysisDiagnostics> {
    if !RULE_IDS.contains(&rule_id) {
        return Ok(AnalysisDiagnostics::default());
    }
    // This standalone entrypoint historically fails on unreadable SQL; its
    // prepared aggregate scanner deliberately tolerates recorded read errors.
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
        for rule in config.rule_applications(rule_id) {
            let policy = if rule.delegate_sql_gaps
                && *rule_id == "postgres-no-generated-column-writes"
            {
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
                    && RulePathFilter::matches_path(root, config, rule, &options.schema_catalog_path)?)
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
            let tolerate_source_failure = catalog_mode
                || (!strict_read_errors
                    && matches!(
                        *rule_id,
                        "postgres-idempotent-insert" | "postgres-no-generated-column-writes"
                    ));
            append_rule(
                root,
                rule_id,
                (policy, explicit_policy),
                &paths,
                facts,
                &mut output,
                tolerate_source_failure,
            )?;
        }
    }
    output.findings.sort();
    output.advisories.sort();
    Ok(output)
}

pub(crate) fn uses_ddl_projection(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "postgres-constraint-validate"
            | "postgres-fk-index"
            | "postgres-identifier-length"
            | "postgres-no-add-column"
            | "postgres-redundant-index"
            | "postgres-require-fk-on-delete"
            | "postgres-require-named-constraints"
    )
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
        let file = if uses_ddl_projection(rule_id) {
            file.ddl_facts()
        } else {
            file
        };
        let rel = relative_slash_path(root, path);
        for (line, head, advisory_by_default) in statements::for_rule(file, rule_id) {
            let line = line.max(1);
            let policy = if advisory_by_default && !explicit_policy {
                Unanalyzable::Advise
            } else {
                policy
            };
            output.unanalyzable(
                policy,
                RuleFinding { causes: Vec::new(),
                    rule: rule_id.to_owned(),
                    file: rel.clone(),
                    line,
                    message: format!(
                        "{rel}:{line}: SQL statement `{head}` could not be analyzed for {rule_id} (unsupported or unparseable SQL). For an intentional statement, use `-- no-mistakes-disable-next-line {rule_id}: reason`, or set options.unanalyzable to advise or ignore"
                    ),
                    import: None,
                    target: Some(head.to_owned()),
                    uncovered_lines: Vec::new(),
                },
            );
        }
    }
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
