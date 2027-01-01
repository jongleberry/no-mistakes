//! Only a mandatory filter can demand truth from a projected value.
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    BinaryOperator, Expr, GroupByExpr, JoinOperator, LimitClause, Query, Select, SelectItem,
    SetExpr, TableFactor, Value,
};

type Proof<'a> = (&'a Select, &'a Expr);

pub(super) fn proofs(select: &Select) -> Vec<Proof<'_>> {
    let mut proofs = Vec::new();
    let mut filters = Vec::new();
    if let Some(predicate) = &select.selection {
        conjuncts(predicate, &mut filters);
    }
    for table in &select.from {
        for join in &table.joins {
            if matches!(
                join.join_operator,
                JoinOperator::Join(_) | JoinOperator::Inner(_)
            ) {
                if let Some(on) = super::super::super::join_expr(&join.join_operator) {
                    conjuncts(on, &mut filters);
                }
            }
        }
    }
    proofs.extend(filters.iter().filter_map(|filter| scalar(filter)));
    for table in &select.from {
        lateral(&table.relation, &filters, true, &mut proofs);
        for join in &table.joins {
            let mandatory = matches!(
                join.join_operator,
                JoinOperator::Join(_) | JoinOperator::Inner(_) | JoinOperator::CrossJoin(_)
            );
            lateral(&join.relation, &filters, mandatory, &mut proofs);
        }
    }
    proofs
}

fn scalar(filter: &Expr) -> Option<Proof<'_>> {
    let Expr::Subquery(query) = filter else {
        return None;
    };
    let inner = limited(query)?;
    let [item] = inner.projection.as_slice() else {
        return None;
    };
    let (Expr::IsNull(column), _) = output(item)? else {
        return None;
    };
    Some((inner, column))
}

fn conjuncts<'a>(expr: &'a Expr, filters: &mut Vec<&'a Expr>) {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            conjuncts(left, filters);
            conjuncts(right, filters);
        }
        Expr::IsTrue(value) => filters.push(unwrap_expr(value)),
        value => filters.push(value),
    }
}

fn limited(query: &Query) -> Option<&Select> {
    let Some(LimitClause::LimitOffset {
        limit: Some(limit),
        limit_by,
        ..
    }) = &query.limit_clause
    else {
        return None;
    };
    if !limit_by.is_empty()
        || !matches!(unwrap_expr(limit), Expr::Value(v)
        if matches!(&v.value, Value::Number(n, _) if n == "1"))
    {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    // Grouping sets can synthesize a NULL absent from every input row.
    matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
        .then_some(select)
}

fn output(item: &SelectItem) -> Option<(&Expr, Option<String>)> {
    match item {
        SelectItem::ExprWithAlias { expr, alias } => {
            Some((unwrap_expr(expr), Some(ident_key(alias))))
        }
        SelectItem::UnnamedExpr(expr) => {
            let expr = unwrap_expr(expr);
            let name = match expr {
                Expr::Identifier(id) => Some(ident_key(id)),
                Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
                _ => None,
            };
            Some((expr, name))
        }
        _ => None,
    }
}

fn lateral<'a>(
    factor: &'a TableFactor,
    filters: &[&Expr],
    mandatory: bool,
    proofs: &mut Vec<Proof<'a>>,
) {
    let TableFactor::Derived {
        lateral: true,
        subquery,
        alias: Some(alias),
        ..
    } = factor
    else {
        return;
    };
    let Some(inner) = limited(subquery) else {
        return;
    };
    for &filter in filters {
        let (value, raw) = match filter {
            Expr::IsNull(column) if mandatory => (unwrap_expr(column), true),
            _ => (filter, false),
        };
        let Expr::CompoundIdentifier(parts) = value else {
            continue;
        };
        let [owner, name] = parts.as_slice() else {
            continue;
        };
        if ident_key(owner) != ident_key(&alias.name) {
            continue;
        }
        for (index, item) in inner.projection.iter().enumerate() {
            let Some((expr, label)) = output(item) else {
                break;
            };
            let label = alias
                .columns
                .get(index)
                .map(|col| ident_key(&col.name))
                .or(label);
            if label != Some(ident_key(name)) {
                continue;
            }
            match (raw, expr) {
                (false, Expr::IsNull(column)) => proofs.push((inner, column)),
                (true, Expr::Identifier(_) | Expr::CompoundIdentifier(_)) => {
                    proofs.push((inner, expr));
                }
                _ => {}
            }
        }
    }
}
