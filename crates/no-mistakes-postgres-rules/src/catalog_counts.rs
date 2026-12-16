//! Compare prepared migration and catalog objects with a saved count baseline.
use anyhow::Result;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod count;
pub mod options;
mod sql_counts;

pub const RULE_ID: &str = "postgres-catalog-counts";

pub fn trigger_functions_unresolved(
    catalog: &SchemaCatalog,
    selectors: Vec<options::ShapeOptions>,
) -> bool {
    selectors
        .into_iter()
        .filter(|s| s.select.is_trigger_body())
        .map(options::compile_shape)
        .collect::<Result<Vec<_>>>()
        .is_ok_and(|shapes| {
            shapes.iter().any(|shape| {
                matches!(
                    catalog.migration_trigger_functions_unresolved(|name, bare| {
                        count::excluded_function(shape, name, bare)
                    }),
                    Ok(true)
                )
            })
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

pub struct CompareInputs<'a> {
    pub root: &'a Path,
    pub catalog: Option<&'a SchemaCatalog>,
    pub sql: &'a [&'a SqlSchemaFileFacts],
    pub embedded_sql: &'a [&'a SqlStatementFileFacts],
    pub shapes: Vec<options::Shape>,
    pub previous: BTreeMap<String, BTreeSet<String>>,
    pub schema_catalog_path: &'a str,
    pub baseline_file: &'a Path,
}

pub fn compare(inputs: CompareInputs<'_>) -> Result<Vec<RuleFinding>> {
    let CompareInputs {
        root,
        catalog,
        sql,
        embedded_sql,
        shapes,
        mut previous,
        schema_catalog_path,
        baseline_file,
    } = inputs;
    let fallback = || match catalog {
        Some(_) => schema_catalog_path.to_owned(),
        None => no_mistakes_invocation::RepoPath::slash_os_display(baseline_file),
    };
    let mut findings = Vec::new();
    for shape in shapes {
        let before = previous.remove(&shape.name).unwrap_or_default();
        let sql_objects = sql_counts::objects(root, sql, embedded_sql, &shape);
        let sql_shape = sql_objects.is_some();
        let after = match sql_objects {
            Some(objects) => objects,
            None => {
                let Some(catalog) = catalog else {
                    continue;
                };
                if catalog_inputs_skipped(catalog, &shape) || !count::complete(catalog, &shape)? {
                    continue;
                }
                count::objects(catalog, &shape)?
            }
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
            catalog.and_then(|catalog| count::location(catalog, &shape, after.difference(&before)))
        };
        let (file, line) = location
            .or_else(|| {
                catalog.and_then(|catalog| {
                    catalog
                        .migration_anchor()
                        .map(|origin| (origin.file.clone(), origin.line))
                })
            })
            .unwrap_or_else(|| (fallback(), 1));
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
        file: if catalog.and_then(|catalog| catalog.migration_anchor()).is_some() {
            no_mistakes_invocation::RepoPath::slash_os_display(baseline_file)
        } else {
            fallback()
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

#[cfg(test)]
mod tests;
