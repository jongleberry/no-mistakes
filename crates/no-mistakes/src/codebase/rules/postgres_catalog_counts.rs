use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{collect_prepared_schema_facts, SchemaCatalog, SqlSchemaFileFacts};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod baseline;
mod count;
pub(crate) use count::trigger_functions_unresolved;
pub(super) mod options;
mod sql_counts;

pub const RULE_ID: &str = "postgres-catalog-counts";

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
        let mut configured = options::compile(rule.try_rule_options()?)?;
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
        configured.schema_catalog_path = facts.catalog_report_path(path).into();
        compare(root, sources, catalog, &sql, configured)
    })
}

fn catalog_inputs_skipped(catalog: &SchemaCatalog, shape: &options::Shape) -> bool {
    let skipped = catalog.skipped();
    match &shape.kind {
        options::Kind::TriggerCrossTableWrite | options::Kind::TriggerRowLock => {
            skipped.omits_tables() || skipped.omits_functions()
        }
        options::Kind::TableColumns { .. }
        | options::Kind::ColumnName { .. }
        | options::Kind::Indexes
        | options::Kind::TableIndexCount { .. } => {
            skipped.omits_tables() || skipped.omits_columns()
        }
        _ => skipped.omits_tables(),
    }
}

fn compare(
    root: &Path,
    sources: &SourceStore,
    catalog: &SchemaCatalog,
    sql: &[&SqlSchemaFileFacts],
    configured: options::Compiled,
) -> Result<Vec<RuleFinding>> {
    let mut previous = baseline::read(root, sources, &configured.baseline_file)?;
    let mut findings = Vec::new();
    for shape in configured.shapes {
        let before = previous.remove(&shape.name).unwrap_or_default();
        let sql_objects = sql_counts::objects(root, sql, &shape);
        let sql_shape = sql_objects.is_some();
        let after = match sql_objects {
            Some(objects) => objects,
            None if catalog_inputs_skipped(catalog, &shape)
                || !count::complete(catalog, &shape)? =>
            {
                continue;
            }
            None => count::objects(catalog, &shape)?,
        };
        let message = match after.len().cmp(&before.len()) {
            std::cmp::Ordering::Greater => format!(
                "count increased from {} to {}; added objects: {}",
                before.len(),
                after.len(),
                after
                    .difference(&before)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            std::cmp::Ordering::Less => format!(
                "count decreased from {} to {}; lower the baseline; removed objects: {}",
                before.len(),
                after.len(),
                before
                    .difference(&after)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            std::cmp::Ordering::Equal => continue,
        };
        let location = if sql_shape {
            after
                .difference(&before)
                .find_map(|object| sql_counts::location(object))
        } else {
            count::location(catalog, &shape, after.difference(&before))
        };
        let (file, line) = location
            .or_else(|| {
                catalog
                    .migration_anchor()
                    .map(|origin| (origin.file.clone(), origin.line))
            })
            .unwrap_or_else(|| (configured.schema_catalog_path.clone(), 1));
        findings.push(RuleFinding {
            rule: RULE_ID.to_string(),
            file,
            line,
            message: format!("{}: {message}", shape.name),
            import: None,
            target: Some(shape.name),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
    findings.extend(previous.into_keys().map(|name| RuleFinding {
        rule: RULE_ID.to_string(),
        file: if catalog.migration_anchor().is_some() {
            no_mistakes_invocation::RepoPath::slash_os_display(&configured.baseline_file)
        } else {
            configured.schema_catalog_path.clone()
        },
        line: 1,
        message: format!("Baseline shape {name} is no longer configured. Restore the shape or remove its baseline entry."),
        import: None,
        target: Some(name),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }));
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
