//! Qualify bare column references inside `ORDER BY` expressions when one relation owns them.
use no_mistakes_postgres_engine::parse_postgres_expression;
use no_mistakes_postgres_sql::SqlInsertSourceShape;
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
                return false;
            };
            *expr = Expr::CompoundIdentifier(vec![Ident::new(qualifier), Ident::new(column)]);
            true
        }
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
fn owner_qualifier<'a>(
    ident: &Ident,
    source: &'a SqlInsertSourceShape,
) -> Option<(&'a str, &'a str)> {
    let name = ident.value.to_ascii_lowercase();
    let relations = source.relations.as_ref()?;
    let owner = match relations.as_slice() {
        [only] => only,
        _ => {
            let mut owners = relations.iter().filter(|relation| {
                relation
                    .columns
                    .as_ref()
                    .is_none_or(|columns| columns.contains(&name))
            });
            let owner = owners.next()?;
            if owners.next().is_some() || owner.columns.is_none() {
                return None;
            }
            owner
        }
    };
    let qualifier = owner.qualifier.as_deref()?;
    let qualified = format!("{qualifier}.{name}");
    // Only a select-list expression of that exact shape can be the one the key names.
    source
        .select_list
        .as_ref()?
        .iter()
        .find(|item| item.eq_ignore_ascii_case(&qualified))
        .and_then(|item| item.split_once('.'))
}

#[cfg(test)]
mod tests;
