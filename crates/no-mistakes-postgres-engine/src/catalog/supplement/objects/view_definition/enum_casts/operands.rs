use super::bindings::{RelationBinding, ScopedBindings, SelectBindings};
use super::casts::{is_text_literal, text_cast_operand};
use super::column_types::{column_exists, column_literal_type};
use super::LiteralType;
use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    SchemaState,
};
use sqlparser::ast::{BinaryOperator, Expr};
use std::collections::BTreeSet;

pub(super) fn comparison_evidence(
    expr: &mut Expr,
    bindings: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> (BTreeSet<LiteralType>, bool) {
    let (left, right) = match expr {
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
        }
        | Expr::IsDistinctFrom(left, right)
        | Expr::IsNotDistinctFrom(left, right) => (left, right),
        _ => return (BTreeSet::new(), false),
    };
    let single_source = select_stack
        .last()
        .and_then(|index| bindings.select(*index))
        .is_some_and(|select| select.single_source && select.names.len() == 1);
    let bound_type = |operand: &Expr| literal_operand_type(operand, bindings, select_stack, state);
    let mut types = BTreeSet::new();
    let mut removed_text_cast = false;
    inspect_comparison(
        left,
        right,
        single_source,
        &bound_type,
        &mut types,
        &mut removed_text_cast,
    );
    inspect_comparison(
        right,
        left,
        single_source,
        &bound_type,
        &mut types,
        &mut removed_text_cast,
    );
    (types, removed_text_cast)
}

fn inspect_comparison(
    column: &mut Expr,
    other: &Expr,
    single_source: bool,
    bound_type: &impl Fn(&Expr) -> Option<LiteralType>,
    types: &mut BTreeSet<LiteralType>,
    removed_text_cast: &mut bool,
) {
    let original = text_cast_operand(column);
    let kind = bound_type(original.unwrap_or(column));
    match kind {
        Some(kind @ LiteralType::Enum(..)) if original.is_none() => {
            types.insert(kind);
        }
        Some(LiteralType::Text) if single_source && original.is_none() => {
            types.insert(LiteralType::Text);
        }
        Some(LiteralType::Varchar) if single_source && is_text_literal(other) => {
            types.insert(LiteralType::Text);
            if let Some(original) = original {
                *column = original.clone();
                *removed_text_cast = true;
            }
        }
        _ => {}
    }
}

fn literal_operand_type(
    expr: &Expr,
    scoped: &ScopedBindings,
    select_stack: &[usize],
    state: &SchemaState,
) -> Option<LiteralType> {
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
                column_literal_type(state, relation, &ident_key(column), 0)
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
) -> Option<LiteralType> {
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
        return column_literal_type(state, &binding.relation, original, 0);
    }
    None
}

fn using_merged(
    bindings: &SelectBindings,
    exposed: &[(&String, &RelationBinding, &str)],
    column: &str,
) -> bool {
    let (left, right) = (&exposed[0].0, &exposed[1].0);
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
) -> Option<LiteralType> {
    for select in select_stack.iter().rev() {
        let Some(bindings) = scoped.select(*select) else {
            continue;
        };
        let Some(targets) = bindings.names.get(&qualifier) else {
            continue;
        };
        let binding = (targets.len() == 1).then(|| targets.first()).flatten()?;
        let original = binding.original_column(&column)?;
        return column_literal_type(state, &binding.relation, original, 0);
    }
    None
}
