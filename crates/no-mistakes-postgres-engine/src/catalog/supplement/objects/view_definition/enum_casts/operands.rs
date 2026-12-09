use super::bindings::{RelationBinding, ScopedBindings, SelectBindings};
use super::column_types::{column_enum_type, column_exists};
use super::EnumType;
use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    SchemaState,
};
use sqlparser::ast::{BinaryOperator, Expr};
use std::collections::BTreeSet;

pub(super) fn comparison_evidence(
    expr: &Expr,
    bindings: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> BTreeSet<EnumType> {
    let operands: Option<[&Expr; 2]> = match expr {
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Eq
                | BinaryOperator::NotEq
                | BinaryOperator::Lt
                | BinaryOperator::LtEq
                | BinaryOperator::Gt
                | BinaryOperator::GtEq,
            right,
        } => Some([left, right]),
        Expr::IsDistinctFrom(left, right) | Expr::IsNotDistinctFrom(left, right) => {
            Some([left, right])
        }
        _ => None,
    };
    operands
        .into_iter()
        .flatten()
        .filter_map(|operand| enum_operand_type(operand, bindings, select_stack, state))
        .collect()
}

fn enum_operand_type(
    expr: &Expr,
    scoped: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> Option<EnumType> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) => {
            scoped_identifier(ident_key(column), scoped, select_stack, state)
        }
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [qualifier, column] => scoped_qualified(
                ident_key(qualifier),
                ident_key(column),
                scoped,
                select_stack,
                state,
            ),
            [schema, table, column] => {
                let relation = &(ident_key(schema), ident_key(table));
                column_enum_type(state, relation, &ident_key(column), 0).cloned()
            }
            _ => None,
        },
        _ => None,
    }
}

fn scoped_identifier(
    column: String,
    scoped: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> Option<EnumType> {
    for select in select_stack.iter().rev() {
        let Some(bindings) = scoped.select(*select) else {
            continue;
        };
        let mut exposed = Vec::new();
        for (name, candidates) in &bindings.names {
            for binding in candidates {
                let Some(original) = binding.original_column(&column) else {
                    continue;
                };
                if column_exists(state, &binding.relation, original, 0) {
                    exposed.push((name, binding, original));
                }
            }
        }
        if exposed.is_empty() {
            continue;
        }
        if exposed.len() == 2 && using_merged(bindings, &exposed, &column) {
            exposed.truncate(1);
        }
        let [(.., binding, original)] = exposed.as_slice() else {
            return None;
        };
        return column_enum_type(state, &binding.relation, original, 0).cloned();
    }
    None
}

fn using_merged(
    bindings: &SelectBindings,
    exposed: &[(&String, &RelationBinding, &str)],
    column: &str,
) -> bool {
    let [(left, ..), (right, ..)] = exposed else {
        return false;
    };
    let (left, right) = if left <= right {
        (left, right)
    } else {
        (right, left)
    };
    bindings
        .using
        .contains(&(left.to_string(), right.to_string(), column.to_string()))
}

fn scoped_qualified(
    qualifier: String,
    column: String,
    scoped: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> Option<EnumType> {
    for select in select_stack.iter().rev() {
        let Some(bindings) = scoped.select(*select) else {
            continue;
        };
        let Some(targets) = bindings.names.get(&qualifier) else {
            continue;
        };
        let binding = (targets.len() == 1).then(|| targets.first()).flatten()?;
        let original = binding.original_column(&column)?;
        return column_enum_type(state, &binding.relation, original, 0).cloned();
    }
    None
}
