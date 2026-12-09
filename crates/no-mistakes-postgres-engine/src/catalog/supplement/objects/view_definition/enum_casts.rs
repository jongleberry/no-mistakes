use no_mistakes_postgres_sql::{
    erased_visit_mut::VisitMutErased,
    idents::{ident_key, unwrap_expr},
    SchemaState,
};
use sqlparser::ast::{BinaryOperator, Expr, Statement, VisitorMut};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

type EnumType = (String, String);

mod bindings;
mod casts;

use bindings::{Bindings, RelationKey};
use casts::{enum_literal_cast, remove_cast};

pub(super) fn strip_contextual(
    statements: &mut [Statement],
    schema: &str,
    state: &SchemaState,
    cte_names: &BTreeSet<String>,
) -> BTreeSet<EnumType> {
    let bindings = Bindings::collect(statements, schema, state, cte_names);
    let mut strip = StripCasts {
        schema,
        state,
        bindings,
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
    bindings: Bindings,
    contexts: Vec<BTreeSet<EnumType>>,
    found: BTreeSet<EnumType>,
}

impl VisitorMut for StripCasts<'_> {
    type Break = ();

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
        current.extend(comparison_evidence(expr, &self.bindings, self.state));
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
    bindings: &Bindings,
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

fn enum_operand_type(expr: &Expr, bindings: &Bindings, state: &SchemaState) -> Option<EnumType> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) => {
            let column = ident_key(column);
            let relations = bindings.names.values().flatten().collect::<BTreeSet<_>>();
            let matches = relations
                .into_iter()
                .filter_map(|relation| {
                    column_enum_type(state, relation, &column).map(|target| (relation, target))
                })
                .collect::<Vec<_>>();
            let [(.., target)] = matches.as_slice() else {
                return None;
            };
            Some((*target).clone())
        }
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [qualifier, column] => {
                let targets = bindings.names.get(&ident_key(qualifier))?;
                if targets.len() != 1 {
                    return None;
                }
                column_enum_type(state, targets.first()?, &ident_key(column)).cloned()
            }
            [schema, table, column] => {
                let relation = &(ident_key(schema), ident_key(table));
                column_enum_type(state, relation, &ident_key(column)).cloned()
            }
            _ => None,
        },
        _ => None,
    }
}

fn column_enum_type<'a>(
    state: &'a SchemaState,
    relation: &RelationKey,
    column: &str,
) -> Option<&'a EnumType> {
    state
        .relations
        .get(relation)?
        .columns
        .iter()
        .find(|candidate| candidate.name == column)?
        .enum_type
        .as_ref()
}
