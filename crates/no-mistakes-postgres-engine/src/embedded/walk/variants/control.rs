use super::super::ScopeVisitor;
use super::Recovered;
use crate::fx::FxHashMap;
use oxc_ast::ast::{ConditionalExpression, LogicalExpression};
use oxc_ast_visit::Visit;
pub(super) mod abrupt;
pub(in crate::embedded::walk) use abrupt::{block_given_exits, GivenExits};
mod if_statement;
pub(in crate::embedded::walk) use if_statement::if_statement;
mod join;
pub(super) mod paths;
mod selection;
pub(super) use join::joined;
use selection::select;
mod truthiness;
pub(in crate::embedded::walk) use paths::branch_paths;
/// What the walk knows before or after one arm of a branch.
#[derive(Clone)]
pub(super) struct Snapshot {
    pub(super) outputs: Option<super::super::outputs::Bindings>,
    // A missing name restores None. Keep Some(empty) distinct for unreachable alternatives.
    pub(super) scopes: Vec<FxHashMap<String, Vec<Recovered>>>,
    /// The plain texts that a call in the arm can change (`given_calls`).
    pub(super) given: super::given_calls::GivenTexts,
}
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk::variants) fn variant_snapshot(&self) -> Snapshot {
        let scopes = self
            .scopes
            .iter()
            .map(|scope| {
                scope
                    .iter()
                    .filter_map(|(name, state)| {
                        state
                            .variants
                            .as_ref()
                            .map(|values| (name.clone(), values.clone()))
                    })
                    .collect()
            })
            .collect();
        Snapshot {
            outputs: self.output_snapshot(),
            scopes,
            given: self.given_texts(),
        }
    }
    pub(in crate::embedded::walk::variants) fn restore_variants(&mut self, snapshot: &Snapshot) {
        self.restore_reachable(snapshot, &[]);
    }
    fn restore_reachable(&mut self, snapshot: &Snapshot, paths: &[Vec<(u64, u32)>]) {
        for (scope, old) in self.scopes.iter_mut().zip(&snapshot.scopes) {
            for (name, state) in scope {
                state.variants = old.get(name).map(|values| paths::reachable(values, paths));
            }
        }
        self.restore_outputs(&snapshot.outputs);
        self.restore_given(&snapshot.given);
    }
    pub(in crate::embedded::walk::variants) fn join_variants(
        &mut self,
        left: &Snapshot,
        right: &Snapshot,
        id: u64,
        arms: (u32, u32),
    ) {
        self.join_outputs(&left.outputs, &right.outputs);
        self.join_scopes(left, right, id, arms, self.scopes.len());
    }
    /// Joins the bindings of the outermost `count` scopes.
    fn join_scopes(
        &mut self,
        left: &Snapshot,
        right: &Snapshot,
        id: u64,
        arms: (u32, u32),
        count: usize,
    ) {
        let off = self
            .append_decision_offs
            .borrow()
            .get(&id)
            .map(|(source, arm)| (id, *source, *arm));
        for (index, scope) in self.scopes.iter_mut().enumerate().take(count) {
            for (name, state) in scope {
                let a = left
                    .scopes
                    .get(index)
                    .and_then(|scope| scope.get(name))
                    .cloned();
                let b = right
                    .scopes
                    .get(index)
                    .and_then(|scope| scope.get(name))
                    .cloned();
                state.variants = joined(a, b, id, arms, off);
            }
        }
        self.join_given(&left.given, &right.given, (None, None));
    }
}
pub(in crate::embedded::walk) fn conditional<'a>(
    visitor: &mut ScopeVisitor<'a>,
    expression: &ConditionalExpression<'a>,
) {
    let (id, truth_arm) =
        super::conditions::choice_id(visitor, &expression.test, expression.span.start);
    let taken = super::conditions::truth_at(visitor, &expression.test);
    visitor.visit_variant_guard(&expression.test);
    let original = visitor.variant_snapshot();
    let paths = visitor.variant_paths.clone();
    let (yes, no) = truthiness::branches(visitor, &expression.test, &paths, id, truth_arm);
    let taken = paths::taken(&yes, &no).or(taken);
    let tainted_test = visitor.expr_references_domain(&expression.test);
    let yes_guard = visitor.domain_guard(&expression.test, true);
    let no_guard = yes_guard.clone().map(|mut guard| {
        guard.include = !guard.include;
        guard
    });
    visitor.restore_reachable(&original, &yes);
    visitor.variant_paths = yes;
    visitor.push_domain_guard(&yes_guard);
    visitor.with_domain_condition(tainted_test, |visitor| {
        visitor.with_control_flow(|visitor| visitor.visit_expression(&expression.consequent));
    });
    visitor.pop_domain_guard(&yes_guard);
    let left = visitor.variant_snapshot();
    visitor.restore_reachable(&original, &no);
    visitor.variant_paths = no;
    visitor.push_domain_guard(&no_guard);
    visitor.with_domain_condition(tainted_test, |visitor| {
        visitor.with_control_flow(|visitor| visitor.visit_expression(&expression.alternate));
    });
    visitor.pop_domain_guard(&no_guard);
    let right = visitor.variant_snapshot();
    visitor.variant_paths = paths;
    match taken {
        Some(true) => select(visitor, &left, &right),
        Some(false) => select(visitor, &right, &left),
        None => visitor.join_variants(&left, &right, id, (truth_arm, 1 - truth_arm)),
    }
}
pub(in crate::embedded::walk) fn logical<'a>(
    visitor: &mut ScopeVisitor<'a>,
    expression: &LogicalExpression<'a>,
) {
    let (id, truth_arm) = if expression.operator == oxc_ast::ast::LogicalOperator::Coalesce {
        (u64::from(expression.span.start), 0)
    } else {
        super::conditions::choice_id(visitor, &expression.left, expression.span.start)
    };
    let right_arm = if expression.operator == oxc_ast::ast::LogicalOperator::And {
        truth_arm
    } else {
        1 - truth_arm
    };
    let take_right = match expression.operator {
        oxc_ast::ast::LogicalOperator::And => {
            super::conditions::truth_at(visitor, &expression.left)
        }
        oxc_ast::ast::LogicalOperator::Or => {
            super::conditions::truth_at(visitor, &expression.left).map(|truth| !truth)
        }
        oxc_ast::ast::LogicalOperator::Coalesce => {
            super::conditions::nullish_at(visitor, &expression.left)
        }
    };
    visitor.visit_variant_guard(&expression.left);
    let original = visitor.variant_snapshot();
    let paths = visitor.variant_paths.clone();
    let (right_paths, omitted_paths) =
        truthiness::logical_branches(visitor, expression, &paths, id, right_arm);
    let take_right = paths::taken(&right_paths, &omitted_paths).or(take_right);
    let tainted_left = visitor.expr_references_domain(&expression.left);
    let guard = match expression.operator {
        oxc_ast::ast::LogicalOperator::And => visitor.domain_guard(&expression.left, true),
        oxc_ast::ast::LogicalOperator::Or => visitor.domain_guard(&expression.left, false),
        oxc_ast::ast::LogicalOperator::Coalesce => None,
    };
    visitor.restore_reachable(&original, &right_paths);
    visitor.variant_paths = right_paths;
    visitor.push_domain_guard(&guard);
    visitor.with_domain_condition(tainted_left, |visitor| {
        visitor.with_control_flow(|visitor| visitor.visit_expression(&expression.right));
    });
    visitor.pop_domain_guard(&guard);
    let right = visitor.variant_snapshot();
    let original = paths::restrict(original, &omitted_paths);
    visitor.variant_paths = paths;
    match take_right {
        Some(true) => select(visitor, &right, &original),
        Some(false) => select(visitor, &original, &right),
        None => visitor.join_variants(&original, &right, id, (1 - right_arm, right_arm)),
    }
}
