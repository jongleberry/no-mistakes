//! Qualify bare column references inside `ORDER BY` expressions when one relation owns them.
use no_mistakes_postgres_engine::parse_postgres_expression;
use no_mistakes_postgres_sql::{
    idents::{ident_key, pg_quote_ident},
    SqlInsertSourceShape,
};
use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Ident};

pub(super) fn qualify_expression(
    expression: &str,
    source: &SqlInsertSourceShape,
) -> Option<String> {
    let mut expr = parse_postgres_expression(expression)?;
    let changed = qualify_expr(&mut expr, source);
    changed.then(|| expr.to_string())
}

fn qualify_expr(expr: &mut Expr, source: &SqlInsertSourceShape) -> bool {
    match expr {
        Expr::Identifier(ident) => {
            let Some((qualifier, column)) = owner_qualifier(ident, source) else {
                return canonicalize_parts(std::slice::from_mut(ident));
            };
            let mut parts = vec![qualifier, column];
            canonicalize_parts(&mut parts);
            *expr = Expr::CompoundIdentifier(parts);
            true
        }
        Expr::CompoundIdentifier(parts) => canonicalize_parts(parts),
        Expr::Nested(inner)
        | Expr::UnaryOp { expr: inner, .. }
        | Expr::Cast { expr: inner, .. } => qualify_expr(inner, source),
        Expr::BinaryOp { left, right, .. }
        | Expr::IsDistinctFrom(left, right)
        | Expr::IsNotDistinctFrom(left, right) => {
            let a = qualify_expr(left, source);
            let b = qualify_expr(right, source);
            a || b
        }
        Expr::Function(func) => qualify_args(&mut func.args, source),
        _ => false,
    }
}

fn canonicalize_parts(parts: &mut [Ident]) -> bool {
    let mut changed = false;
    for part in parts {
        if no_mistakes_postgres_sql::conflict::unnest_position_label(&part.to_string()).is_some() {
            continue;
        }
        let key = ident_key(part);
        let canonical = pg_quote_ident(&key);
        if canonical.starts_with('"') {
            if part.quote_style != Some('"') || part.value != key {
                *part = Ident::with_quote('"', key);
                changed = true;
            }
        } else if part.quote_style.is_some() {
            *part = Ident::new(canonical);
            changed = true;
        }
    }
    changed
}

fn qualify_args(args: &mut FunctionArguments, source: &SqlInsertSourceShape) -> bool {
    let FunctionArguments::List(list) = args else {
        return false;
    };
    let mut changed = false;
    for arg in &mut list.args {
        let (FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))
        | FunctionArg::Named {
            arg: FunctionArgExpr::Expr(expr),
            ..
        }
        | FunctionArg::ExprNamed {
            arg: FunctionArgExpr::Expr(expr),
            ..
        }) = arg
        else {
            continue;
        };
        changed |= qualify_expr(expr, source);
    }
    changed
}

/// A bare column name resolves to `relation.column` only when exactly one relation in scope
/// can supply it: the sole relation, or the only one whose declared columns include the name.
/// A relation with unknown columns (a plain table) makes a multi-relation scope ambiguous.
fn owner_qualifier(ident: &Ident, source: &SqlInsertSourceShape) -> Option<(Ident, Ident)> {
    let key = ident_key(ident);
    let relations = source.relations.as_ref()?;
    let owner = match relations.as_slice() {
        [only] => only,
        _ => {
            let mut owners = relations.iter().filter(|relation| {
                relation
                    .columns
                    .as_ref()
                    .is_none_or(|columns| columns.contains(&key))
            });
            let owner = owners.next()?;
            if owners.next().is_some() || owner.columns.is_none() {
                return None;
            }
            owner
        }
    };
    let qualifier = owner.qualifier.as_deref()?;
    // Match parsed identifier identities so quoted case and qualification stay intact.
    source.select_list.as_ref()?.iter().find_map(|item| {
        let Expr::CompoundIdentifier(parts) = parse_postgres_expression(item)? else {
            return None;
        };
        let [q, c] = parts.as_slice() else {
            return None;
        };
        (ident_key(q) == qualifier && ident_key(c) == key).then(|| (q.clone(), c.clone()))
    })
}

#[cfg(test)]
mod tests;
