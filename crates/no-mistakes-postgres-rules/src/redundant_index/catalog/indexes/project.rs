use super::super::super::redundancy::{compatible_keys, same_key};
use super::{usable, CatalogIndexInfo, Index, SqlCreateIndexMetadata};
use no_mistakes_postgres_sql::{order_by_ascending, parse_postgres_sql, SqlIndexParam};
use sqlparser::ast::{Expr, Statement};

pub(super) fn project(catalog: &CatalogIndexInfo) -> Result<Option<Index<'_>>, &'static str> {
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
    const UNSUPPORTED: &str =
        "the index has unsupported key ordering, operator class, or collation";
    let mut gap = None;
    let mut collations = Vec::new();
    let columns = index
        .columns
        .iter()
        .zip(&catalog.keys)
        .map(|(parsed, key)| {
            let expr = no_mistakes_postgres_sql::idents::unwrap_expr(&parsed.column.expr);
            let (base, collation) = match expr {
                Expr::Collate { expr, collation } => (expr.as_ref(), Some(collation.to_string())),
                _ => (expr, None),
            };
            if key.column.is_none() {
                gap = Some("the index has an expression key");
            } else if parsed.operator_class.is_some() || collation.is_some() {
                gap.get_or_insert(UNSUPPORTED);
            } else if !key.ordering_supported {
                // Without a visible modifier the catalog's ordering gap is unexplained.
                return Err(UNSUPPORTED);
            }
            collations.push(key.collation.clone().or(collation));
            let ascending = order_by_ascending(&parsed.column.options).unwrap_or(true);
            let nulls_first = parsed.column.options.nulls_first.unwrap_or(!ascending);
            Ok(SqlIndexParam {
                name: key.column.clone(),
                expression: base.to_string(),
                opclass: key
                    .opclass
                    .clone()
                    .or_else(|| parsed.operator_class.as_ref().map(ToString::to_string)),
                ordering: Some(if ascending { "asc" } else { "desc" }.to_string()),
                nulls_ordering: Some(if nulls_first { "first" } else { "last" }.to_string()),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Index {
        catalog,
        gap,
        collations,
        metadata: SqlCreateIndexMetadata {
            name: Some(no_mistakes_postgres_sql::idents::catalog_name_key(
                &catalog.name,
            )),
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

// Preserve standalone catalog gaps. Only dismiss one when the matching key
// expressions have peers and every such comparison is provably incompatible.
pub(super) fn needs_review(index: &Index<'_>, indexes: &[Index<'_>]) -> bool {
    let a = &index.metadata;
    let mut equal_peer = false;
    for other in indexes {
        let b = &other.metadata;
        if a.name == b.name
            || a.predicate_key != b.predicate_key
            || a.columns.len() > b.columns.len()
            || !a
                .columns
                .iter()
                .zip(&b.columns)
                .all(|(x, y)| same_key(x, y))
        {
            continue;
        }
        // A longer peer can disprove dismissal, but cannot by itself
        // justify suppressing a standalone gap.
        let prefix = a.columns.len() < b.columns.len();
        equal_peer |= !prefix;
        if !index.catalog.unique
            && !index.protected()
            && other.collations.starts_with(&index.collations)
            && compatible_keys(a, b, prefix || other.protected(), true)
        {
            return true;
        }
    }
    !equal_peer
}
