use super::alias::resolve_column;
use super::alias_sql::{column_ident, function_call_name, function_expr_args, unwrap_nested};
use no_mistakes_postgres_engine::CatalogTable;
use sqlparser::ast::{BinaryOperator, Expr, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn expr_proves_exactly_one(
    table: &CatalogTable,
    expected: &BTreeSet<&str>,
    expr: &Expr,
) -> bool {
    let Expr::BinaryOp { left, op, right } = unwrap_nested(expr) else {
        return false;
    };
    match op {
        BinaryOperator::And => {
            expr_proves_exactly_one(table, expected, left)
                || expr_proves_exactly_one(table, expected, right)
        }
        BinaryOperator::Eq => {
            count_eq_proves(table, expected, left, right)
                || count_eq_proves(table, expected, right, left)
        }
        BinaryOperator::NotEq if expected.len() == 2 => {
            pair_xor_proves(table, expected, left, right)
        }
        BinaryOperator::Or => or_branches_prove_exactly_one(table, expected, expr),
        _ => false,
    }
}

fn count_eq_proves(
    table: &CatalogTable,
    expected: &BTreeSet<&str>,
    call_side: &Expr,
    num_side: &Expr,
) -> bool {
    let Some(target) = unsigned_int(num_side) else {
        return false;
    };
    let Expr::Function(function) = unwrap_nested(call_side) else {
        return false;
    };
    let expected_count = match function_call_name(function).as_deref() {
        Some("num_nonnulls") => 1,
        Some("num_nulls") => expected.len().saturating_sub(1),
        _ => return false,
    };
    let Some(args) = function_expr_args(function) else {
        return false;
    };
    if target != expected_count || args.len() != expected.len() {
        return false;
    }
    let mut found = BTreeSet::new();
    for arg in args {
        let Some(col) = column_ident(arg).and_then(|ident| resolve_column(table, &ident)) else {
            return false;
        };
        if !found.insert(col) {
            return false;
        }
    }
    found == *expected
}

fn unsigned_int(expr: &Expr) -> Option<usize> {
    let Expr::Value(value) = unwrap_nested(expr) else {
        return None;
    };
    let Value::Number(digits, false) = &value.value else {
        return None;
    };
    digits.parse().ok()
}

fn pair_xor_proves(
    table: &CatalogTable,
    expected: &BTreeSet<&str>,
    left: &Expr,
    right: &Expr,
) -> bool {
    let (Some((lc, ln)), Some((rc, rn))) =
        (nullness_pred(table, left), nullness_pred(table, right))
    else {
        return false;
    };
    ln == rn && lc != rc && expected.contains(lc) && expected.contains(rc)
}

fn nullness_pred<'a>(table: &'a CatalogTable, expr: &Expr) -> Option<(&'a str, bool)> {
    match unwrap_nested(expr) {
        Expr::IsNotNull(inner) => Some((resolve_column(table, &column_ident(inner)?)?, true)),
        Expr::IsNull(inner) => Some((resolve_column(table, &column_ident(inner)?)?, false)),
        _ => None,
    }
}

fn or_branches_prove_exactly_one(
    table: &CatalogTable,
    expected: &BTreeSet<&str>,
    expr: &Expr,
) -> bool {
    let mut branches = Vec::new();
    collect_or_branches(expr, &mut branches);
    !branches.is_empty()
        && branches
            .into_iter()
            .all(|b| and_branch_proves_one(table, expected, b))
}

fn collect_or_branches<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::BinaryOp {
        left,
        op: BinaryOperator::Or,
        right,
    } = unwrap_nested(expr)
    {
        collect_or_branches(left, out);
        collect_or_branches(right, out);
    } else {
        out.push(expr);
    }
}

fn and_branch_proves_one(table: &CatalogTable, expected: &BTreeSet<&str>, branch: &Expr) -> bool {
    let mut state: BTreeMap<&str, bool> = BTreeMap::new();
    collect_and_nullness(table, expected, branch, &mut state);
    state.len() == expected.len() && state.values().filter(|&&nonnull| nonnull).count() == 1
}

fn collect_and_nullness<'a>(
    table: &'a CatalogTable,
    expected: &BTreeSet<&str>,
    expr: &Expr,
    state: &mut BTreeMap<&'a str, bool>,
) {
    let expr = unwrap_nested(expr);
    if let Expr::BinaryOp {
        left,
        op: BinaryOperator::And,
        right,
    } = expr
    {
        collect_and_nullness(table, expected, left, state);
        collect_and_nullness(table, expected, right, state);
        return;
    }
    if let Some((col, nonnull)) = nullness_pred(table, expr) {
        if expected.contains(col) {
            state.insert(col, nonnull);
        }
    }
}
