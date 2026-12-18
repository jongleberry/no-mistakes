//! Narrow a key to the literal set a dominating equality guard admits.
use super::{
    unwrap_ts_wrappers, Arc, Domain, FxHashMap, FxHashSet, RefinedDomain, Row, Rows, ScopeVisitor,
};
use crate::embedded::walk::domain_guards::arm_exits;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{BinaryOperator, Expression, IfStatement, LogicalOperator, Statement};
use oxc_span::GetSpan;
mod switch;
use std::collections::BTreeSet;
use switch::switch_narrowing;

const LIMIT: usize = 64;

pub(in crate::embedded::walk) struct KeyNarrowingCheckpoint {
    scope: usize,
    refinements: Option<FxHashMap<String, RefinedDomain>>,
    conflicts: Option<FxHashSet<String>>,
}

impl ScopeVisitor<'_> {
    /// Narrowings are statement-list local: a `break` out of one must not
    /// decide a later call the guard never dominated.
    pub(in crate::embedded::walk) fn key_narrowing_checkpoint(&self) -> KeyNarrowingCheckpoint {
        let scope = self.scopes.len().saturating_sub(1);
        let domains = self.domains();
        KeyNarrowingCheckpoint {
            scope,
            refinements: domains.refinements.get(&scope).cloned(),
            conflicts: domains.refinement_conflicts.get(&scope).cloned(),
        }
    }

    pub(in crate::embedded::walk) fn restore_key_narrowing(
        &mut self,
        checkpoint: KeyNarrowingCheckpoint,
    ) {
        let domains = &mut self.literal_objects.closed.domains;
        match checkpoint.refinements {
            Some(frame) => {
                domains.refinements.insert(checkpoint.scope, frame);
            }
            None => {
                domains.refinements.remove(&checkpoint.scope);
            }
        }
        match checkpoint.conflicts {
            Some(names) => {
                domains.refinement_conflicts.insert(checkpoint.scope, names);
            }
            None => {
                domains.refinement_conflicts.remove(&checkpoint.scope);
            }
        }
    }
    /// After `if (key !== 'x' && key !== 'y') throw` or a switch whose default
    /// throws, later statements in the same block can only see the listed
    /// literals. The overlay is positional, so reads the guard does not
    /// dominate keep any declared domain underneath.
    pub(in crate::embedded::walk) fn note_key_narrowing(&mut self, statement: &Statement<'_>) {
        let narrowed = match statement {
            Statement::IfStatement(if_statement) => inequality_narrowing(if_statement),
            Statement::SwitchStatement(switch) => switch_narrowing(switch),
            _ => None,
        };
        let Some((key, literals)) = narrowed else {
            return;
        };
        if literals.is_empty()
            || literals.len() > LIMIT
            || self.domains().reassigned.contains(key.as_str())
        {
            return;
        }
        let Some(scope) = self.domain_scope(key.as_str()) else {
            return;
        };
        // A guard in a nested block proves nothing about reads outside it.
        if scope + 1 != self.scopes.len() {
            return;
        }
        let literals = self.intersect_declared(scope, key.as_str(), literals);
        if literals.is_empty() {
            return;
        }
        let count = literals.len();
        let rows = Arc::new(Rows {
            items: literals
                .into_iter()
                .map(|value| Row::from_iter([(String::new(), value)]))
                .collect(),
            count,
        });
        self.refine_domain(
            scope,
            key.as_str(),
            Domain {
                id: statement.span().start,
                rows,
                field: None,
                typed: false,
                after: statement.span().end,
            },
        );
    }

    fn intersect_declared(&self, scope: usize, key: &str, literals: Vec<String>) -> Vec<String> {
        let Some(domain) = self
            .domains()
            .frames
            .get(scope)
            .and_then(|frame| frame.get(key))
            .filter(|domain| domain.rows.count == domain.rows.items.len())
        else {
            return literals;
        };
        let key = domain.field.as_deref().unwrap_or("");
        let declared = domain
            .rows
            .items
            .iter()
            .filter_map(|row| row.get(key).map(String::as_str))
            .collect::<BTreeSet<_>>();
        literals
            .into_iter()
            .filter(|value| declared.contains(value.as_str()))
            .collect()
    }
}

fn inequality_narrowing(statement: &IfStatement<'_>) -> Option<(String, Vec<String>)> {
    if !arm_exits(&statement.consequent) {
        return None;
    }
    let mut parts = Vec::new();
    conjuncts(&statement.test, &mut parts);
    let mut key = None;
    let mut literals = Vec::new();
    let mut unique = BTreeSet::new();
    for conjunct in parts {
        let Expression::BinaryExpression(binary) = unwrap_ts_wrappers(conjunct) else {
            return None;
        };
        if binary.operator != BinaryOperator::StrictInequality {
            return None;
        }
        let (subject, literal) = literal_comparison(&binary.left, &binary.right)?;
        let Expression::Identifier(id) = unwrap_ts_wrappers(subject) else {
            return None;
        };
        if key.as_deref().is_some_and(|name| name != id.name.as_str()) {
            return None;
        }
        key = Some(id.name.to_string());
        if unique.insert(literal.clone()) {
            literals.push(literal);
        }
    }
    Some((key?, literals))
}

fn conjuncts<'a>(expression: &'a Expression<'a>, out: &mut Vec<&'a Expression<'a>>) {
    match unwrap_ts_wrappers(expression) {
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            conjuncts(&logical.left, out);
            conjuncts(&logical.right, out);
        }
        other => out.push(other),
    }
}

fn literal_comparison<'a>(
    left: &'a Expression<'a>,
    right: &'a Expression<'a>,
) -> Option<(&'a Expression<'a>, String)> {
    match (string(left), string(right)) {
        (None, Some(literal)) => Some((left, literal)),
        (Some(literal), None) => Some((right, literal)),
        _ => None,
    }
}

fn string(expression: &Expression<'_>) -> Option<String> {
    if let Expression::StringLiteral(value) = unwrap_ts_wrappers(expression) {
        Some(js_literal(value).into_owned())
    } else {
        None
    }
}
