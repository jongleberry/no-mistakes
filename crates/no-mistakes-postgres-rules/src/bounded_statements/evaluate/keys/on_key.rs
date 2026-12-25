//! Which pins of a relation fix a column or an expression of one of its keys.
use super::folded::pinned_columns;
use super::implied::source_column;
use super::view;
use crate::bounded_statements::arrays::key_visible;
use crate::bounded_statements::view_bounds::ViewBounds;
use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlBoundItemKind};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::Expr;

/// The column that each pin of `item` fixes, with the checks of its table when that is known.
pub(in super::super) fn table_pinned_columns(
    item: &SqlBoundItem,
    catalog: &SchemaCatalog,
) -> Vec<Option<String>> {
    let table = match &item.kind {
        SqlBoundItemKind::Table(name) => catalog.bounded_relation(name),
        _ => None,
    };
    match table {
        Some(table) => pinned_columns(item, table),
        None => item
            .pins
            .iter()
            .map(|pin| pin.expression.is_none().then(|| pin.column.clone()))
            .collect(),
    }
}

pub(in super::super) fn key_pins(
    item: &SqlBoundItem,
    name: &str,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Vec<bool> {
    let Some(table) = catalog.bounded_relation(name) else {
        return view::key_pins(item, name, catalog);
    };
    let mut columns = catalog
        .unique_keys_including_migrations(name, item.only)
        .concat();
    columns.extend(views.keys.columns(&table.name).map(str::to_owned));
    let mut expressions = Vec::new();
    for key in catalog
        .bounded_unique_indexes_for_scan(name, item.only)
        .iter()
        .flat_map(|index| &index.keys)
    {
        match unwrap_expr(key) {
            Expr::Identifier(ident) => columns.push(ident_key(ident)),
            // A positional alias can give one column the name of another.
            _ if !item.column_aliases.is_empty() => {}
            key => {
                columns.extend(source_column(key, table));
                expressions.push(key);
            }
        }
    }
    item.pins
        .iter()
        .zip(pinned_columns(item, table))
        .map(|(pin, pinned)| {
            pin.expression
                .as_ref()
                .is_some_and(|expression| expressions.contains(&expression))
                || pinned.is_some_and(|pinned| {
                    columns.iter().any(|column| {
                        key_visible(table, &item.column_aliases, column) == Some(pinned.as_str())
                    })
                })
        })
        .collect()
}
