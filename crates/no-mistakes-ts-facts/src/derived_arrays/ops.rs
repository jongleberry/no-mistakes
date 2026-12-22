use super::eval::{boolean, eval, Env, Eval};
use super::Val;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, Expression, LogicalExpression, LogicalOperator,
    UnaryExpression, UnaryOperator,
};

pub(super) fn unary(u: &UnaryExpression<'_>, env: &Env<'_, '_>) -> Eval {
    match u.operator {
        UnaryOperator::LogicalNot => Ok(Val::Bool(!boolean(&u.argument, env)?)),
        UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => {
            match unwrap_ts_wrappers(&u.argument) {
                Expression::NumericLiteral(n) => {
                    Ok(Val::Num(if u.operator == UnaryOperator::UnaryNegation {
                        -n.value
                    } else {
                        n.value
                    }))
                }
                _ => Err("it uses syntax that is not a closed value".into()),
            }
        }
        _ => Err("it uses syntax that is not a closed value".into()),
    }
}

pub(super) fn logical(l: &LogicalExpression<'_>, env: &Env<'_, '_>) -> Eval {
    // JavaScript reads the right side only when the left does not decide the
    // result, so a guard such as `c.kind === 'x' && c.live` never reads `live`
    // for a row of another kind.
    let decides = match l.operator {
        LogicalOperator::And => false,
        LogicalOperator::Or => true,
        _ => return Err("it uses `??`".into()),
    };
    if boolean(&l.left, env)? == decides {
        return Ok(Val::Bool(decides));
    }
    Ok(Val::Bool(boolean(&l.right, env)?))
}

pub(super) fn comparison(b: &BinaryExpression<'_>, env: &Env<'_, '_>) -> Eval {
    if !matches!(
        b.operator,
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
    ) {
        return Err("it uses an operator other than === or !==".into());
    }
    let same = match (eval(&b.left, env)?, eval(&b.right, env)?) {
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Num(x), Val::Num(y)) => x == y,
        (Val::Null, Val::Null) => true,
        (Val::Null, Val::Str(_) | Val::Bool(_) | Val::Num(_))
        | (Val::Str(_) | Val::Bool(_) | Val::Num(_), Val::Null) => false,
        _ => return Err("a comparison is not between closed values".into()),
    };
    Ok(Val::Bool(
        same == (b.operator == BinaryOperator::StrictEquality),
    ))
}
