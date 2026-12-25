use super::conditions::column;
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::SqlWriteClaim;
use crate::SqlRelationPredicateFact;
use sqlparser::ast::{
    BinaryOperator, Cte, Expr, Query, Select, SetExpr, TableFactor, TableWithJoins,
};

mod read;

/// The `WITH` reads the write `target` is joined to on a same-named column.
pub(super) fn claims(
    sql: &str,
    target: &SqlRelationPredicateFact,
    tables: &[TableWithJoins],
    selection: Option<&Expr>,
    with: &[&Cte],
    positions: super::super::value::PlaceholderPositions<'_>,
) -> Vec<SqlWriteClaim> {
    let Some(selection) = selection else {
        return Vec::new();
    };
    // FROM and USING items that name a WITH item, by the name they go by.
    let sources: Vec<(String, usize)> = tables
        .iter()
        .enumerate()
        .flat_map(|(index, table)| {
            (index > 0)
                .then_some(&table.relation)
                .into_iter()
                .chain(table.joins.iter().map(|join| &join.relation))
        })
        .filter_map(|factor| {
            let (name, alias) = plain_table(factor)?;
            Some((alias.unwrap_or_else(|| name.clone()), find(with, &name)?))
        })
        .collect();
    let mut conjuncts = Vec::new();
    flatten(selection, &mut conjuncts);
    conjuncts
        .into_iter()
        .filter_map(|expr| match expr {
            Expr::BinaryOp {
                left,
                op: BinaryOperator::Eq,
                right,
            } => match (unwrap_expr(left), unwrap_expr(right)) {
                (other, Expr::Subquery(query)) | (Expr::Subquery(query), other) => {
                    subquery(other, query, target, with)
                }
                (left, right) => joined(left, right, target, &sources)
                    .or_else(|| joined(right, left, target, &sources)),
            },
            Expr::AnyOp {
                left,
                compare_op: BinaryOperator::Eq,
                right,
                ..
            } => match unwrap_expr(right) {
                Expr::Subquery(query) => subquery(left, query, target, with),
                _ => None,
            },
            Expr::In {
                expr,
                target: sqlparser::ast::InTarget::Subquery(query),
                negated: false,
                ..
            } => subquery(expr, query, target, with),
            _ => None,
        })
        .filter_map(|(at, key)| read::claim(sql, with, at, &key, positions))
        .collect()
}

fn flatten<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            flatten(left, out);
            flatten(right, out);
        }
        other => out.push(other),
    }
}

/// `target.key = source.key`.
fn joined(
    own: &Expr,
    other: &Expr,
    target: &SqlRelationPredicateFact,
    sources: &[(String, usize)],
) -> Option<(usize, String)> {
    let (key, true) = column(own, target)? else {
        return None;
    };
    let Expr::CompoundIdentifier(parts) = other else {
        return None;
    };
    let [source, name] = parts.as_slice() else {
        return None;
    };
    let source = ident_key(source);
    let (_, at) = sources.iter().find(|(visible, _)| *visible == source)?;
    (ident_key(name) == key).then_some((*at, key))
}

/// `key IN (SELECT key FROM item)`, or the same with `=`.
fn subquery(
    own: &Expr,
    query: &Query,
    target: &SqlRelationPredicateFact,
    with: &[&Cte],
) -> Option<(usize, String)> {
    let (key, _) = column(own, target)?;
    let select = plain_select(query)?;
    let ([source], [sqlparser::ast::SelectItem::UnnamedExpr(expr)]) =
        (select.from.as_slice(), select.projection.as_slice())
    else {
        return None;
    };
    if !source.joins.is_empty() || read::column_name(expr)?.1 != key {
        return None;
    }
    let (name, _) = plain_table(&source.relation)?;
    Some((find(with, &name)?, key))
}

fn plain_select(query: &Query) -> Option<&Select> {
    match (query.with.as_ref(), query.body.as_ref()) {
        (None, SetExpr::Select(select)) => Some(select),
        _ => None,
    }
}

/// The unqualified name and alias of a table reference.
fn plain_table(factor: &TableFactor) -> Option<(String, Option<String>)> {
    match factor {
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } if name.0.len() == 1 => Some((
            crate::idents::object_name_key(name),
            alias.as_ref().map(|alias| ident_key(&alias.name)),
        )),
        _ => None,
    }
}

/// The innermost `WITH` item of that name.
fn find(with: &[&Cte], name: &str) -> Option<usize> {
    with.iter()
        .rposition(|cte| ident_key(&cte.alias.name) == name)
}
