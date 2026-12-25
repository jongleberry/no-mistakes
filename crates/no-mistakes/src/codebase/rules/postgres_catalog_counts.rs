use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::collect_prepared_schema_facts;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod baseline;
mod embedded;
pub(crate) use options::trigger_functions_unresolved;
pub(super) mod options;

pub use no_mistakes_postgres_rules::catalog_counts::RULE_ID;

pub(crate) fn sql_shapes_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-shape", "sql-unanalyzable"])
}

pub(crate) fn sql_complexity_shapes_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-shape"])
}

pub(crate) fn sql_failure_lines_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-unanalyzable"])
}

fn selector_requested(rule: &crate::config::v2::schema::RuleDef, kinds: &[&str]) -> bool {
    rule.options
        .get("shapes")
        .and_then(serde_yaml::Value::as_sequence)
        .is_some_and(|shapes| {
            shapes.iter().any(|shape| {
                shape
                    .get("select")
                    .and_then(|select| select.get("kind"))
                    .and_then(serde_yaml::Value::as_str)
                    .is_some_and(|kind| kinds.contains(&kind))
            })
        })
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule, compile_applications);

fn compile_applications(config: &NoMistakesConfig) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        options::compile(rule)?;
    }
    Ok(())
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut all_findings = Vec::new();
    for (application_index, rule) in config.rule_applications(RULE_ID).iter().enumerate() {
        let sql_facts =
            facts.for_sql_application_with_advice(application_index, rule.name.as_deref());
        let configured = options::compile(rule)?;
        let path = &configured.schema_catalog_path;
        let catalog = super::selected_schema_catalog(root, config, rule, facts, path)?;
        if catalog.is_none() && configured.sql.is_none() {
            continue;
        }
        let (sql, embedded_scan) = if let Some(options) = &configured.sql {
            let mut files =
                super::selected_rule_files_with_sources(root, config, rule, files, sources)?;
            files.retain(|path| configured.paths.includes(&relative_slash_path(root, path)));
            let sql = collect_prepared_schema_facts(root, &files, options, facts)?;
            if sql.is_empty() && !configured.scan_embedded {
                let anchor = super::config_diagnostic::ConfigAnchor::resolve(
                    root,
                    config,
                    Some(sources),
                    rule,
                );
                all_findings.push(anchor.emit(
                    RULE_ID,
                    anchor.option_line("sqlInclude"),
                    "SQL selectors matched no SQL files under this rule's include and exclude filters. Widen the rule-level include to cover files matched by sqlInclude, or adjust sqlInclude and exclude so their scopes overlap.".to_string(),
                    None,
                    Some("sqlInclude".to_string()),
                ));
                continue;
            }
            let embedded_scan = if configured.scan_embedded {
                embedded::scan(
                    root,
                    &files,
                    &sql_facts,
                    &configured.embedded,
                    configured.fail_unanalyzable,
                    configured.advise_unanalyzable,
                )?
            } else {
                embedded::Scan::default()
            };
            (sql, embedded_scan)
        } else {
            (Vec::new(), embedded::Scan::default())
        };
        let previous = baseline::read(root, sources, &configured.baseline_file)?;
        let baseline_file =
            no_mistakes_invocation::RepoPath::slash_os_display(&configured.baseline_file);
        let rows = super::config_diagnostic::ConfigAnchor::baseline(root, &baseline_file, sources);
        let mut findings = no_mistakes_postgres_rules::catalog_counts::compare(
            no_mistakes_postgres_rules::catalog_counts::CompareInputs {
                root,
                catalog,
                sql: &sql,
                embedded_sql: &embedded_scan.statements,
                shapes: configured.shapes,
                previous,
                schema_catalog_path: facts.catalog_report_path(path),
                baseline_file: &configured.baseline_file,
                baseline_line: &|shape| rows.key_line(shape),
            },
        )?;
        findings.extend(embedded_scan.findings);
        all_findings.extend(findings);
    }
    super::sort_findings(&mut all_findings);
    Ok(all_findings)
}
