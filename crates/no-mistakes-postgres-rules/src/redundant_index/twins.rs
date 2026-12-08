mod creators;
mod project;
mod reasons;

use super::catalog::usable_index;
use super::RULE_ID;
use no_mistakes_postgres_engine::{
    EmbeddedSqlOptions, SchemaCatalog, SqlObligationVerdict, SqlVerdictStatus,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use project::project;
use std::collections::BTreeMap;
use std::path::Path;

pub use creators::SchemaInput;

const CHECK: &str = "narrower-partial-twin";

pub struct CatalogInput<'a> {
    pub path: &'a str,
    pub file: Option<&'a Path>,
    pub schema: &'a SchemaCatalog,
}

pub struct TwinsEvaluation {
    pub advisories: Vec<SqlObligationVerdict>,
    pub failures: Vec<RuleFinding>,
}

pub fn evaluate(
    root: &Path,
    catalog: CatalogInput<'_>,
    schema_inputs: &[SchemaInput<'_>],
    sources: &impl RuleSources,
    allow_directive: &str,
    twin_reasons: &BTreeMap<String, String>,
) -> anyhow::Result<TwinsEvaluation> {
    let mut failures = Vec::new();
    let mut advisories = Vec::new();
    let creators = creators::collect(root, schema_inputs, catalog.schema, sources, &mut failures);
    let mut tokens = BTreeMap::new();
    let tables = catalog.schema.tables().map(|table| {
        (
            &table.name,
            catalog.schema.table_line(&table.name),
            table.indexes.as_slice(),
        )
    });
    let views = catalog
        .schema
        .views()
        .filter(|view| view.materialized)
        .filter_map(|view| {
            Some((
                &view.name,
                catalog.schema.view_line(&view.name),
                view.indexes.as_deref()?,
            ))
        });
    for (relation, catalog_line, catalog_indexes) in tables.chain(views) {
        let mut indexes = Vec::new();
        for index in catalog_indexes {
            let Some(predicate) = index
                .predicate
                .as_deref()
                .filter(|_| index.access_method == "btree" && usable_index(index))
            else {
                continue;
            };
            if let Some(partial) = project(index, predicate) {
                indexes.push(partial);
            } else {
                let (file, line, source) = catalog_source(&catalog, catalog_line, sources)?;
                advisories.push(advisory(
                    file,
                    line,
                    &source,
                    SqlVerdictStatus::Abstain,
                    format!(
                        "Cannot analyze partial index {}.{} for narrower twins: its catalog predicate or definition could not be parsed.",
                        relation, index.name,
                    ),
                ));
            }
        }
        for narrow in &indexes {
            if narrow.index.unique || narrow.index.primary || narrow.index.constraint_backed {
                continue;
            }
            let Some(broad) = indexes
                .iter()
                .filter(|broad| {
                    narrow.key == broad.key
                        && narrow.conjuncts.len() > broad.conjuncts.len()
                        && narrow.conjuncts.is_superset(&broad.conjuncts)
                })
                .max_by_key(|broad| (broad.conjuncts.len(), &broad.index.name))
            else {
                continue;
            };
            let name = format!("{relation}.{}", narrow.index.name);
            if twin_reasons.contains_key(&name) {
                continue;
            }
            let creator = creators::unique(&creators, relation, &narrow.index.name);
            let (file, line, source) = if let Some(creator) = creator {
                let Some(source) =
                    creators::read_source(root, sources, creator.path, &mut failures)
                else {
                    continue;
                };
                let tokens = tokens
                    .entry(creator.path)
                    .or_insert_with(|| reasons::tokenize(&source));
                if reasons::has_reason(tokens, creator, allow_directive) {
                    continue;
                }
                (
                    relative_slash_path(root, creator.path),
                    creator.line,
                    source,
                )
            } else {
                catalog_source(&catalog, catalog_line, sources)?
            };
            advisories.push(advisory(
                file,
                line,
                &source,
                SqlVerdictStatus::Violation,
                format!(
                    "{name} has the same keys and a strictly narrower predicate than {}. Measure whether the narrower index helps and record a reason to keep it.",
                    broad.index.name,
                ),
            ));
        }
    }
    failures.sort();
    failures.dedup();
    Ok(TwinsEvaluation {
        advisories,
        failures,
    })
}

fn catalog_source(
    catalog: &CatalogInput<'_>,
    line: usize,
    sources: &impl RuleSources,
) -> anyhow::Result<(String, usize, std::sync::Arc<str>)> {
    let Some(file) = catalog.file else {
        return Ok((catalog.path.into(), 1, "".into()));
    };
    let source = sources.read_source_path(file)?;
    Ok((catalog.path.into(), line, source))
}

fn advisory(
    file: String,
    line: usize,
    source: &str,
    status: SqlVerdictStatus,
    reason: String,
) -> SqlObligationVerdict {
    let start = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
        .nth(line.saturating_sub(1))
        .unwrap_or(0) as u32;
    SqlObligationVerdict {
        profile: EmbeddedSqlOptions::default(),
        rule: RULE_ID.into(),
        application: None,
        subcheck: CHECK.into(),
        file,
        span: (start, start),
        status,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec![reason],
    }
}

#[cfg(test)]
mod tests;
