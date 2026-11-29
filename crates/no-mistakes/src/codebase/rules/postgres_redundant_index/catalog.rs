use super::findings::{finding, stale_allowlist};
use super::{CompiledOptions, RULE_ID};
use crate::codebase::postgres::{CatalogCoverage, CatalogIndexInfo, SchemaCatalog};
use no_mistakes_postgres_sql::{order_by_ascending, parse_postgres_sql};
use no_mistakes_rule_kernel::finding::RuleFinding;
use sqlparser::ast::Statement;
use std::collections::BTreeSet;

mod partial;

pub(super) struct Diagnostic {
    target: String,
    line: usize,
    message: String,
}

struct Index<'a> {
    catalog: &'a CatalogIndexInfo,
    keys: Vec<Key>,
    includes: BTreeSet<String>,
}

#[derive(PartialEq, Eq)]
struct Key {
    name: String,
    ascending: bool,
    nulls_first: bool,
}

pub(super) fn scan(catalog: &SchemaCatalog) -> anyhow::Result<Vec<Diagnostic>> {
    anyhow::ensure!(
        catalog.coverage() == CatalogCoverage::Complete,
        "{RULE_ID}: schemaCatalogPath requires a complete catalog; regenerate it with `no-mistakes postgres catalog --coverage complete`"
    );
    let mut diagnostics = Vec::new();
    for table in catalog.tables() {
        let line = catalog.table_line(&table.name);
        diagnostics.extend(partial::vacuous_predicates(table, line));
        let indexes: Vec<_> = table.indexes.iter().filter_map(project).collect();
        for index in &indexes {
            if index.catalog.unique || index.catalog.primary || index.catalog.constraint_backed {
                continue;
            }
            if let Some(covering) = indexes.iter().find(|covering| covers(index, covering)) {
                let target = format!("{}.{}", table.name, index.catalog.name);
                let relation = if index.keys.len() < covering.keys.len() {
                    "its keys are a strict prefix of"
                } else {
                    "its key is covered by"
                };
                diagnostics.push(Diagnostic {
                    line,
                    message: format!(
                        "{target}: redundant index — {relation} {} with the same predicate; drop it",
                        covering.catalog.name,
                    ),
                    target,
                });
            }
        }
    }
    Ok(diagnostics)
}

fn usable(catalog: &CatalogIndexInfo) -> bool {
    catalog.valid && catalog.ready && catalog.live
}

fn project(catalog: &CatalogIndexInfo) -> Option<Index<'_>> {
    if !usable(catalog) || catalog.access_method != "btree"
        || catalog.keys.is_empty()
        || !catalog.keys.iter().all(|key| key.ordering_supported)
    {
        return None;
    }
    let mut statements = parse_postgres_sql(&catalog.definition).ok()?;
    let Statement::CreateIndex(index) = statements.pop()? else {
        return None;
    };
    if !statements.is_empty() || index.columns.len() != catalog.keys.len() {
        return None;
    }
    let keys = index
        .columns
        .iter()
        .zip(&catalog.keys)
        .map(|(parsed, key)| {
            let ascending = order_by_ascending(&parsed.column.options).unwrap_or(true);
            Some(Key {
                name: key.column.clone()?,
                ascending,
                nulls_first: parsed.column.options.nulls_first.unwrap_or(!ascending),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Index {
        catalog,
        keys,
        includes: index
            .include
            .iter()
            .map(|column| column.value.clone())
            .collect(),
    })
}

fn covers(index: &Index<'_>, covering: &Index<'_>) -> bool {
    index.catalog.name != covering.catalog.name
        && index.catalog.predicate == covering.catalog.predicate
        && (index.keys.len() < covering.keys.len()
            || (index.keys.len() == 1
                && covering.keys.len() == 1
                && (covering.catalog.primary || covering.catalog.constraint_backed)))
        && index.keys.iter().zip(&covering.keys).all(|(left, right)| {
            left == right
                || (index.keys.len() == 1
                    && left.name == right.name
                    && left.ascending != right.ascending
                    && left.nulls_first != right.nulls_first)
        })
        && index.includes.iter().all(|column| {
            covering.includes.contains(column)
                || covering.keys.iter().any(|key| &key.name == column)
        })
}

pub(super) fn findings(
    path: &str,
    diagnostics: &[Diagnostic],
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let mut used = BTreeSet::new();
    let mut findings = Vec::new();
    for index in diagnostics {
        if opts.allowed_indexes.contains(&index.target) {
            used.insert(index.target.clone());
            continue;
        }
        findings.push(finding(
            path,
            index.line,
            index.message.clone(),
            &index.target,
        ));
    }
    findings.extend(stale_allowlist(opts, &used));
    findings
}
