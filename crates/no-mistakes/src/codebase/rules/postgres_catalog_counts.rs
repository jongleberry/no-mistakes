use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::collect_prepared_schema_facts;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod baseline;
pub(crate) use options::trigger_functions_unresolved;
pub(super) mod options;

pub use no_mistakes_postgres_rules::catalog_counts::RULE_ID;

pub(crate) fn sql_shapes_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-shape", "sql-unanalyzable"])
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
        options::compile(rule.try_rule_options()?)?;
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
    super::run_rule_applications(config, RULE_ID, |rule| {
        let configured = options::compile(rule.try_rule_options()?)?;
        let path = &configured.schema_catalog_path;
        let Some(catalog) = super::selected_schema_catalog(root, config, rule, facts, path)? else {
            return Ok(Vec::new());
        };
        let sql = if let Some(options) = &configured.sql {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, files, sources)?;
            let sql = collect_prepared_schema_facts(root, &files, options, facts)?;
            if sql.is_empty() {
                let anchor = super::config_diagnostic::ConfigAnchor::resolve(
                    root,
                    config,
                    Some(sources),
                    rule,
                );
                return Ok(vec![anchor.emit(
                    RULE_ID,
                    anchor.option_line("sqlInclude"),
                    "SQL selectors matched no SQL files under this rule's include and exclude filters. Widen the rule-level include to cover files matched by sqlInclude, or adjust sqlInclude and exclude so their scopes overlap.".to_string(),
                    None,
                    Some("sqlInclude".to_string()),
                )]);
            }
            sql
        } else {
            Vec::new()
        };
        let previous = baseline::read(root, sources, &configured.baseline_file)?;
        no_mistakes_postgres_rules::catalog_counts::compare(
            root,
            catalog,
            &sql,
            configured.shapes,
            previous,
            facts.catalog_report_path(path),
            &configured.baseline_file,
        )
    })
}
