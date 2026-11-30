use super::Diagnostic;
use crate::codebase::postgres::CatalogIndexInfo;
use no_mistakes_postgres_sql::{order_by_ascending, parse_postgres_sql};
use sqlparser::ast::{Expr, Statement};
use std::collections::BTreeSet;

struct Index<'a> {
    catalog: &'a CatalogIndexInfo,
    keys: Vec<Key>,
    includes: BTreeSet<String>,
}

#[derive(PartialEq, Eq)]
struct Key {
    name: String,
    operator_class: Option<sqlparser::ast::ObjectName>,
    collation: Option<String>,
    ascending: bool,
    nulls_first: bool,
}

pub(super) fn scan(
    name: &str,
    line: usize,
    indexes: &[CatalogIndexInfo],
    partition: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let indexes: Vec<_> = indexes.iter().filter_map(|index| {
        match project(index) {
            Ok(value) => value,
            Err(()) => {
                let target = format!("{name}.{}", index.name);
                diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), format!(
                    "{target}: cannot verify postgres-redundant-index because the catalog index definition could not be parsed; regenerate the catalog or review its definition.",
                )));
                None
            }
        }
    }).collect();
    for index in &indexes {
        if index.catalog.unique
            || index.catalog.primary
            || index.catalog.constraint_backed
            || index.catalog.attached_partition == Some(true)
        {
            continue;
        }
        if let Some(covering) = indexes.iter().find(|covering| covers(index, covering)) {
            if partition && index.catalog.attached_partition.is_none() {
                diagnostics.push(Diagnostic::unanalyzable(line, format!(
                    "{name}.{}: cannot verify whether the index is attached to a parent index; regenerate the schema catalog.",
                    index.catalog.name,
                )));
                continue;
            }
            let target = format!("{name}.{}", index.catalog.name);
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
                allow_target: None,
            });
        }
    }
}

pub(super) fn usable(catalog: &CatalogIndexInfo) -> bool {
    catalog.valid && catalog.ready && catalog.live
}

fn project(catalog: &CatalogIndexInfo) -> Result<Option<Index<'_>>, ()> {
    if !usable(catalog) || catalog.access_method != "btree" {
        return Ok(None);
    }
    let mut statements = parse_postgres_sql(&catalog.definition).map_err(|_| ())?;
    let Some(Statement::CreateIndex(index)) = statements.pop() else {
        return Err(());
    };
    if !statements.is_empty() || index.columns.len() != catalog.keys.len() {
        return Err(());
    }
    if catalog.keys.is_empty() || !catalog.keys.iter().all(|key| key.ordering_supported) {
        return Ok(None);
    }
    let Some(keys) = index
        .columns
        .iter()
        .zip(&catalog.keys)
        .map(|(parsed, key)| {
            let ascending = order_by_ascending(&parsed.column.options).unwrap_or(true);
            Some(Key {
                name: key.column.clone()?,
                operator_class: parsed.operator_class.clone(),
                collation: match no_mistakes_postgres_sql::idents::unwrap_expr(&parsed.column.expr)
                {
                    Expr::Collate { collation, .. } => Some(
                        no_mistakes_postgres_sql::idents::object_name_identity(collation),
                    ),
                    _ => None,
                },
                ascending,
                nulls_first: parsed.column.options.nulls_first.unwrap_or(!ascending),
            })
        })
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    Ok(Some(Index {
        catalog,
        keys,
        includes: index
            .include
            .iter()
            .map(|column| column.value.clone())
            .collect(),
    }))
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
                    && left.operator_class == right.operator_class
                    && left.collation == right.collation
                    && left.ascending != right.ascending
                    && left.nulls_first != right.nulls_first)
        })
        && index.includes.iter().all(|column| {
            covering.includes.contains(column)
                || covering.keys.iter().any(|key| &key.name == column)
        })
}
