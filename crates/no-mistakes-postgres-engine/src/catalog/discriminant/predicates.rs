use super::{ident_key, text_literal};
use no_mistakes_postgres_sql::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, Expr};

pub(super) fn columns(expr: &Expr, qualifier: &str) -> Option<(String, String)> {
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::And,
        right,
    } = unwrap_expr(expr)
    else {
        return None;
    };
    match (predicate(left, qualifier)?, predicate(right, qualifier)?) {
        (Predicate::ForeignKey(child), Predicate::Discriminant(parent))
        | (Predicate::Discriminant(parent), Predicate::ForeignKey(child)) => Some((child, parent)),
        _ => None,
    }
}

enum Predicate {
    ForeignKey(String),
    Discriminant(String),
}

fn predicate(expr: &Expr, qualifier: &str) -> Option<Predicate> {
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    } = unwrap_expr(expr)
    else {
        return None;
    };
    equality(left, right, qualifier).or_else(|| equality(right, left, qualifier))
}

fn equality(column: &Expr, input: &Expr, qualifier: &str) -> Option<Predicate> {
    let key = match unwrap_expr(column) {
        Expr::Identifier(column) => ident_key(column),
        Expr::CompoundIdentifier(parts) => {
            let [owner, column] = parts.as_slice() else {
                return None;
            };
            if ident_key(owner) != qualifier {
                return None;
            }
            ident_key(column)
        }
        _ => return None,
    };
    let input = unwrap_expr(input);
    if text_literal(input) && key != "id" {
        return Some(Predicate::Discriminant(key));
    }
    let Expr::CompoundIdentifier(parts) = input else {
        return None;
    };
    let [owner, column] = parts.as_slice() else {
        return None;
    };
    (key == "id" && ident_key(owner) == "new").then(|| Predicate::ForeignKey(ident_key(column)))
}
