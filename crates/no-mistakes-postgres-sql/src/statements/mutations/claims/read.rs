use crate::idents::{ident_key, unwrap_expr};
use crate::statements::SqlWriteClaim;
use sqlparser::ast::{
    Cte, Expr, Ident, ObjectName, Select, SelectItem, SelectItemQualifiedWildcardKind, TableFactor,
};

/// The read of `with[at]` when its output `key` is that column of a base table.
pub(super) fn claim(
    sql: &str,
    with: &[&Cte],
    at: usize,
    key: &str,
    positions: super::super::super::value::PlaceholderPositions<'_>,
) -> Option<SqlWriteClaim> {
    let cte = with.get(at)?;
    let select = super::plain_select(&cte.query)?;
    let qualifier = source_qualifier(cte, select, key)?;
    let names: Vec<String> = with[..at]
        .iter()
        .map(|cte| ident_key(&cte.alias.name))
        .collect();
    let table = source_table(select, qualifier.as_deref(), &names)?;
    Some(SqlWriteClaim {
        table,
        relations: super::super::super::predicates::select_relations_projected(
            sql,
            select,
            &names,
            positions,
            &super::super::super::predicates::Identity,
        ),
        predicate_sql: super::super::super::select::where_and_join_text(
            select.selection.as_ref(),
            &select.from,
        ),
    })
}

pub(super) fn column_name(expr: &Expr) -> Option<(Option<String>, String)> {
    match unwrap_expr(expr) {
        Expr::Identifier(name) => Some((None, ident_key(name))),
        Expr::CompoundIdentifier(parts) => {
            let (name, rest) = parts.split_last()?;
            Some((rest.last().map(ident_key), ident_key(name)))
        }
        _ => None,
    }
}

/// The qualifier of the column that `cte` outputs as `key`, when it outputs a
/// same-named column.
fn source_qualifier(cte: &Cte, select: &Select, key: &str) -> Option<Option<String>> {
    let renames = &cte.alias.columns;
    let output = |index: usize, own: &Ident| {
        renames
            .get(index)
            .map_or_else(|| ident_key(own), |column| ident_key(&column.name))
    };
    select
        .projection
        .iter()
        .enumerate()
        .find_map(|(index, item)| {
            let (expr, alias) = match item {
                SelectItem::UnnamedExpr(expr) => (expr, None),
                SelectItem::ExprWithAlias { expr, alias } => (expr, Some(alias)),
                SelectItem::Wildcard(_) if renames.is_empty() => return Some(None),
                SelectItem::QualifiedWildcard(
                    SelectItemQualifiedWildcardKind::ObjectName(name),
                    _,
                ) if renames.is_empty() => return Some(last_part(name)),
                _ => return None,
            };
            let (qualifier, column) = column_name(expr)?;
            let own = match unwrap_expr(expr) {
                Expr::Identifier(name) => name,
                Expr::CompoundIdentifier(parts) => parts.last()?,
                _ => return None,
            };
            (column == key && output(index, alias.unwrap_or(own)) == key).then_some(qualifier)
        })
}

fn last_part(name: &ObjectName) -> Option<String> {
    name.0.last()?.as_ident().map(ident_key)
}

fn source_table(select: &Select, qualifier: Option<&str>, ctes: &[String]) -> Option<String> {
    let mut factors = select.from.iter().flat_map(|table| {
        std::iter::once(&table.relation).chain(table.joins.iter().map(|join| &join.relation))
    });
    let factor = match qualifier {
        Some(qualifier) => factors.find(|factor| {
            matches!(factor, TableFactor::Table { name, alias, .. } if alias.as_ref().map_or_else(
                || last_part(name),
                |alias| Some(ident_key(&alias.name)),
            ).as_deref() == Some(qualifier))
        })?,
        None => {
            let only = factors.next()?;
            if factors.next().is_some() {
                return None;
            }
            only
        }
    };
    match factor {
        TableFactor::Table {
            name, args: None, ..
        } => super::super::super::predicates::base_table(name, ctes),
        _ => None,
    }
}
