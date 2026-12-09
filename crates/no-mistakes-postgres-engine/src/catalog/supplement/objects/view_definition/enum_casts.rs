use no_mistakes_postgres_sql::{
    erased_visit_mut::VisitMutErased,
    idents::{ident_key, unwrap_expr},
    SchemaState,
};
use sqlparser::ast::{BinaryOperator, Expr, Select, Statement, VisitorMut};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

type EnumType = (String, String);

mod bindings;
mod casts;
mod column_types;

use bindings::{ScopedBindings, SelectBindings};
use casts::{enum_literal_cast, remove_cast};
use column_types::column_enum_type;

pub(super) fn strip_contextual(
    statements: &mut [Statement],
    schema: &str,
    state: &SchemaState,
    cte_names: &BTreeSet<String>,
) -> BTreeSet<EnumType> {
    let bindings = ScopedBindings::collect(statements, schema, state, cte_names);
    let mut strip = StripCasts {
        schema,
        state,
        bindings,
        next_select: 0,
        select_stack: Vec::new(),
        contexts: Vec::new(),
        found: BTreeSet::new(),
    };
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut strip);
    }
    strip.found
}

struct StripCasts<'a> {
    schema: &'a str,
    state: &'a SchemaState,
    bindings: ScopedBindings,
    next_select: usize,
    select_stack: Vec<usize>,
    contexts: Vec<BTreeSet<EnumType>>,
    found: BTreeSet<EnumType>,
}

impl VisitorMut for StripCasts<'_> {
    type Break = ();

    fn pre_visit_select(&mut self, _select: &mut Select) -> ControlFlow<()> {
        self.select_stack.push(self.next_select);
        self.next_select += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _select: &mut Select) -> ControlFlow<()> {
        self.select_stack.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        let outer = self.contexts.last().cloned().unwrap_or_default();
        if let Some(target) = enum_literal_cast(expr, self.schema, self.state) {
            if outer.contains(&target) {
                self.found.insert(target);
                remove_cast(expr);
            }
        }
        let mut current = if matches!(expr, Expr::Nested(_)) {
            outer
        } else {
            BTreeSet::new()
        };
        let bindings = self
            .select_stack
            .last()
            .and_then(|select| self.bindings.select(*select));
        current.extend(comparison_evidence(expr, bindings, self.state));
        self.contexts.push(current);
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, _: &mut Expr) -> ControlFlow<()> {
        self.contexts.pop();
        ControlFlow::Continue(())
    }
}

fn comparison_evidence(
    expr: &Expr,
    bindings: Option<&SelectBindings>,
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
        .filter_map(|operand| enum_operand_type(operand, bindings, state))
        .collect()
}

fn enum_operand_type(
    expr: &Expr,
    bindings: Option<&SelectBindings>,
    state: &SchemaState,
) -> Option<EnumType> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) => {
            let bindings = bindings?;
            let column = ident_key(column);
            let matches = bindings
                .names
                .values()
                .flatten()
                .filter_map(|binding| {
                    let original = binding.original_column(&column)?;
                    column_enum_type(state, &binding.relation, original, 0)
                        .map(|target| (binding, target))
                })
                .collect::<Vec<_>>();
            let [(.., target)] = matches.as_slice() else {
                return None;
            };
            Some((*target).clone())
        }
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [qualifier, column] => {
                let targets = bindings?.names.get(&ident_key(qualifier))?;
                if targets.len() != 1 {
                    return None;
                }
                let binding = targets.first()?;
                let column_key = ident_key(column);
                let column = binding.original_column(&column_key)?;
                column_enum_type(state, &binding.relation, column, 0).cloned()
            }
            [schema, table, column] => {
                let relation = &(ident_key(schema), ident_key(table));
                column_enum_type(state, relation, &ident_key(column), 0).cloned()
            }
            _ => None,
        },
        _ => None,
    }
}
