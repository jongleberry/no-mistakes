use crate::idents::{catalog_object_name, ident_key, unwrap_expr};
use crate::statement_facts::SqlCatalogPredicate;
use sqlparser::ast::{BinaryOperator, Expr, Select, Spanned, TableFactor, Value};
use std::collections::BTreeSet;

pub(super) fn collect(select: &Select, ctes: &[String]) -> Vec<SqlCatalogPredicate> {
    let Some(selection) = select
        .selection
        .as_ref()
        .filter(|expr| has_disjunction(expr))
    else {
        return Vec::new();
    };
    let [from] = select.from.as_slice() else {
        return Vec::new();
    };
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = &from.relation
    else {
        return Vec::new();
    };
    if !from.joins.is_empty()
        || alias
            .as_ref()
            .is_some_and(|alias| !alias.columns.is_empty())
    {
        return Vec::new();
    }
    if super::super::predicates::base_table(name, ctes).is_none() {
        return Vec::new();
    }
    let Some(table) = catalog_object_name(name) else {
        return Vec::new();
    };
    let qualifier = alias
        .as_ref()
        .map(|alias| &alias.name)
        .or_else(|| name.0.last().and_then(|part| part.as_ident()))
        .map(ident_key);
    let mut predicates = Vec::new();
    let mut conjuncts = Vec::new();
    terms(selection, &BinaryOperator::And, &mut conjuncts);
    for conjunct in conjuncts {
        let mut arms = Vec::new();
        terms(conjunct, &BinaryOperator::Or, &mut arms);
        if arms.len() < 2 {
            continue;
        }
        let position = conjunct.span().start;
        let mut vacuous_columns = BTreeSet::new();
        for arm in &arms {
            if let Expr::IsNull(value) = arm {
                if let Some(column) = column(value, qualifier.as_deref()) {
                    vacuous_columns.insert(column);
                }
            }
        }
        let equal_parameter_columns =
            same_parameter_columns(&arms, qualifier.as_deref()).unwrap_or_default();
        if !vacuous_columns.is_empty() || !equal_parameter_columns.is_empty() {
            predicates.push(SqlCatalogPredicate {
                table: table.clone(),
                line: position.line.max(1) as usize,
                column: position.column.max(1) as usize,
                vacuous_columns: vacuous_columns.into_iter().collect(),
                equal_parameter_columns,
            });
        }
    }
    predicates
}

fn has_disjunction(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            op: BinaryOperator::Or,
            ..
        } => true,
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => has_disjunction(left) || has_disjunction(right),
        _ => false,
    }
}

fn terms<'a>(expr: &'a Expr, operator: &BinaryOperator, out: &mut Vec<&'a Expr>) {
    let expr = unwrap_expr(expr);
    if let Expr::BinaryOp { left, op, right } = expr {
        if op == operator {
            terms(left, operator, out);
            terms(right, operator, out);
            return;
        }
    }
    out.push(expr);
}

fn column(expr: &Expr, qualifier: Option<&str>) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(name) => Some(ident_key(name)),
        Expr::CompoundIdentifier(names) => match names.as_slice() {
            [prefix, name] if qualifier == Some(ident_key(prefix).as_str()) => {
                Some(ident_key(name))
            }
            _ => None,
        },
        _ => None,
    }
}

fn parameter(expr: &Expr) -> Option<&str> {
    let Expr::Value(value) = unwrap_expr(expr) else {
        return None;
    };
    match &value.value {
        Value::Placeholder(name) if name.starts_with('$') => Some(name),
        _ => None,
    }
}

fn same_parameter_columns(arms: &[&Expr], qualifier: Option<&str>) -> Option<Vec<String>> {
    let mut shared = None;
    let mut columns = BTreeSet::new();
    for arm in arms {
        let Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        } = arm
        else {
            return None;
        };
        let (column, parameter) = column(left, qualifier)
            .zip(parameter(right))
            .or_else(|| column(right, qualifier).zip(parameter(left)))?;
        if parameter != *shared.get_or_insert(parameter) || !columns.insert(column) {
            return None;
        }
    }
    Some(columns.into_iter().collect())
}
