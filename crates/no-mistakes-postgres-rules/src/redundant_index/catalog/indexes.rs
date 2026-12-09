use super::super::redundancy::covers as shared_covers;
use super::Diagnostic;
use no_mistakes_postgres_engine::CatalogIndexInfo;
use no_mistakes_postgres_sql::{
    order_by_ascending, parse_postgres_sql, SqlCreateIndexMetadata, SqlIndexParam,
};
use sqlparser::ast::{Expr, Statement};

struct Index<'a> {
    catalog: &'a CatalogIndexInfo,
    metadata: SqlCreateIndexMetadata,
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
            Err(reason) => {
                let target = format!("{name}.{}", index.name);
                diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), raw_index_target(name, &index.name), format!(
                    "{target}: cannot verify postgres-redundant-index because {reason}; regenerate the catalog or review its definition.",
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
                let target = format!("{name}.{}", index.catalog.name);
                diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), raw_index_target(name, &index.catalog.name), format!(
                    "{target}: cannot verify whether the index is attached to a parent index; regenerate the schema catalog.",
                )));
                continue;
            }
            let target = format!("{name}.{}", index.catalog.name);
            let relation = if index.metadata.columns.len() < covering.metadata.columns.len() {
                "its keys are a strict prefix of"
            } else {
                "its key is covered by"
            };
            diagnostics.push(Diagnostic {
                line,
                file: None,
                message: format!(
                    "{target}: redundant index — {relation} {} with the same predicate; drop it",
                    covering.catalog.name,
                ),
                target,
                allow_target: None,
                raw_target: Some(raw_index_target(name, &index.catalog.name)),
            });
        }
    }
}

pub fn usable(catalog: &CatalogIndexInfo) -> bool {
    catalog.valid && catalog.ready && catalog.live
}

fn project(catalog: &CatalogIndexInfo) -> Result<Option<Index<'_>>, &'static str> {
    if !usable(catalog) || catalog.access_method != "btree" {
        return Ok(None);
    }
    const UNPARSEABLE: &str = "the catalog index definition could not be parsed";
    let mut statements = parse_postgres_sql(&catalog.definition).map_err(|_| UNPARSEABLE)?;
    let Some(Statement::CreateIndex(index)) = statements.pop() else {
        return Err(UNPARSEABLE);
    };
    if !statements.is_empty() || index.columns.len() != catalog.keys.len() {
        return Err(UNPARSEABLE);
    }
    if catalog.keys.is_empty() {
        return Ok(None);
    }
    let columns = index
        .columns
        .iter()
        .zip(&catalog.keys)
        .map(|(parsed, key)| {
            let name = key
                .column
                .clone()
                .ok_or("the index has an expression key")?;
            let collation = matches!(
                no_mistakes_postgres_sql::idents::unwrap_expr(&parsed.column.expr),
                Expr::Collate { .. }
            );
            if !key.ordering_supported || parsed.operator_class.is_some() || collation {
                return Err("the index has unsupported key ordering, operator class, or collation");
            }
            let ascending = order_by_ascending(&parsed.column.options).unwrap_or(true);
            let nulls_first = parsed.column.options.nulls_first.unwrap_or(!ascending);
            Ok(SqlIndexParam {
                name: Some(name),
                expression: key.expression.clone(),
                opclass: None,
                ordering: Some(if ascending { "asc" } else { "desc" }.to_string()),
                nulls_ordering: Some(if nulls_first { "first" } else { "last" }.to_string()),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Index {
        catalog,
        metadata: SqlCreateIndexMetadata {
            name: Some(catalog.name.clone()),
            columns,
            include_columns: index
                .include
                .iter()
                .map(|column| column.value.clone())
                .collect(),
            unique: catalog.unique,
            predicate_key: catalog
                .predicate
                .as_deref()
                .map(no_mistakes_postgres_engine::catalog::normalize_expression),
            ..SqlCreateIndexMetadata::default()
        },
    }))
}

fn covers(index: &Index<'_>, covering: &Index<'_>) -> bool {
    index.catalog.name != covering.catalog.name
        && shared_covers(
            &index.metadata,
            &covering.metadata,
            covering.catalog.primary || covering.catalog.constraint_backed,
        )
}

pub(super) fn raw_index_target(relation: &str, stored: &str) -> String {
    use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_suffix_name};
    let name = relation_suffix_name(&catalog_name_key(stored));
    format!("{relation}.{name}")
}
