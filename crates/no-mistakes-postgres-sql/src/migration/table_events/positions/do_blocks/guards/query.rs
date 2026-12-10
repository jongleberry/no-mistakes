use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    BinaryOperator, Expr, GroupByExpr, Query, SelectItem, SetExpr, TableFactor, Value,
};

pub(super) type Comparison<'a> = (String, &'a Expr);

pub(super) fn lookup(subquery: &Query) -> Option<(Vec<String>, Vec<Comparison<'_>>)> {
    let SetExpr::Select(select) = subquery.body.as_ref() else {
        return None;
    };
    if subquery.with.is_some()
        || subquery.limit_clause.is_some()
        || subquery.fetch.is_some()
        || select.having.is_some()
        || select.into.is_some()
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers) if keys.is_empty() && modifiers.is_empty())
        || !returns_catalog_rows(&select.projection)
    {
        return None;
    }
    let [from] = &select.from[..] else {
        return None;
    };
    let TableFactor::Table {
        name,
        alias: None,
        args: None,
        sample: None,
        ..
    } = &from.relation
    else {
        return None;
    };
    if !from.joins.is_empty() {
        return None;
    }
    let parts: Vec<_> = name
        .0
        .iter()
        .map(|part| part.as_ident().map(ident_key))
        .collect::<Option<_>>()?;
    let pairs = predicates(select.selection.as_ref()?)?;
    Some((parts, pairs))
}

fn returns_catalog_rows(projection: &[SelectItem]) -> bool {
    match projection {
        [SelectItem::UnnamedExpr(Expr::Value(value))] => matches!(value.value, Value::Number(_, _)),
        [SelectItem::Wildcard(options)] => options == &Default::default(),
        _ => false,
    }
}

fn predicates(expr: &Expr) -> Option<Vec<(String, &Expr)>> {
    let mut todo = vec![unwrap_expr(expr)];
    let mut pairs = Vec::new();
    while let Some(expr) = todo.pop() {
        let Expr::BinaryOp { left, op, right } = expr else {
            return None;
        };
        match op {
            BinaryOperator::And if pairs.len() + todo.len() < 2 => {
                todo.extend([unwrap_expr(left), unwrap_expr(right)]);
            }
            BinaryOperator::Eq => {
                let Expr::Identifier(column) = unwrap_expr(left) else {
                    return None;
                };
                pairs.push((ident_key(column), unwrap_expr(right)));
            }
            _ => return None,
        }
    }
    Some(pairs)
}
