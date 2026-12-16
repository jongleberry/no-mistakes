use super::{name, unwrap_ast};
use crate::flow_index::{subset_mask, FlowIndex, Request};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::LogicalOperator::{And, Or};
use rustc_hash::FxHashSet;

#[derive(Clone, PartialEq, Eq, Hash)]
enum LeftoversSource {
    Alias(Request),
    Field(Request, u8),
}

// An absent outcome is unreachable. An empty set is reachable without proving absence.
type Outcome = Option<FxHashSet<LeftoversSource>>;

pub(in crate::ts) struct LeftoversGuard {
    when_true: Outcome,
    when_false: Outcome,
    may_change_leftovers: bool,
}

impl LeftoversGuard {
    fn unknown(may_change_leftovers: bool) -> Self {
        Self {
            when_true: Some(FxHashSet::default()),
            when_false: Some(FxHashSet::default()),
            may_change_leftovers,
        }
    }

    fn literal(value: bool) -> Self {
        Self {
            when_true: value.then(FxHashSet::default),
            when_false: (!value).then(FxHashSet::default),
            may_change_leftovers: false,
        }
    }

    fn and(self, right: Self) -> Self {
        Self {
            when_false: alternatives(
                self.when_false,
                sequence(
                    self.when_true.clone(),
                    right.when_false,
                    right.may_change_leftovers,
                ),
            ),
            when_true: sequence(self.when_true, right.when_true, right.may_change_leftovers),
            may_change_leftovers: self.may_change_leftovers || right.may_change_leftovers,
        }
    }

    fn or(self, right: Self) -> Self {
        Self {
            when_true: alternatives(
                self.when_true,
                sequence(
                    self.when_false.clone(),
                    right.when_true,
                    right.may_change_leftovers,
                ),
            ),
            when_false: sequence(
                self.when_false,
                right.when_false,
                right.may_change_leftovers,
            ),
            may_change_leftovers: self.may_change_leftovers || right.may_change_leftovers,
        }
    }
}

fn sequence(left: Outcome, right: Outcome, right_may_write: bool) -> Outcome {
    let mut left = left?;
    if right_may_write {
        // An unmodeled later effect could refill an absent field or replace its receiver.
        left.clear();
    }
    left.extend(right?);
    Some(left)
}

fn alternatives(left: Outcome, right: Outcome) -> Outcome {
    match (left, right) {
        (Some(mut left), Some(right)) => {
            left.retain(|source| right.contains(source));
            Some(left)
        }
        (outcome, None) | (None, outcome) => outcome,
    }
}

impl FlowIndex {
    pub(in crate::ts) fn leftovers_guard(&self, test: &Expression<'_>) -> Option<LeftoversGuard> {
        self.current.map(|_| self.leftovers_outcomes(test))
    }

    fn leftovers_outcomes(&self, test: &Expression<'_>) -> LeftoversGuard {
        let test = unwrap_ast(test);
        match test {
            Expression::LogicalExpression(expr) => match expr.operator {
                And => self
                    .leftovers_outcomes(&expr.left)
                    .and(self.leftovers_outcomes(&expr.right)),
                Or => self
                    .leftovers_outcomes(&expr.left)
                    .or(self.leftovers_outcomes(&expr.right)),
                _ => LeftoversGuard::unknown(true),
            },
            Expression::BooleanLiteral(value) => LeftoversGuard::literal(value.value),
            _ if self.absence_literal(test) => LeftoversGuard::literal(false),
            _ => {
                let Some((source, on_true)) = self.leftovers_test(test) else {
                    return LeftoversGuard::unknown(true);
                };
                let mut guard = LeftoversGuard::unknown(false);
                let outcome = if on_true {
                    &mut guard.when_true
                } else {
                    &mut guard.when_false
                };
                *outcome = Some(FxHashSet::from_iter([source]));
                guard
            }
        }
    }

    fn leftovers_test(&self, test: &Expression<'_>) -> Option<(LeftoversSource, bool)> {
        use oxc_syntax::operator::BinaryOperator::{StrictEquality, StrictInequality};
        let test = unwrap_ast(test);
        let (value, on_true) = match test {
            Expression::Identifier(_) | Expression::StaticMemberExpression(_) => (test, false),
            Expression::UnaryExpression(expr) if expr.operator.is_not() => (&expr.argument, true),
            Expression::BinaryExpression(expr)
                if matches!(expr.operator, StrictEquality | StrictInequality) =>
            {
                let other = if self.absence_literal(&expr.right) {
                    &expr.left
                } else if self.absence_literal(&expr.left) {
                    &expr.right
                } else {
                    return None;
                };
                (other, expr.operator == StrictEquality)
            }
            _ => return None,
        };
        let source = match unwrap_ast(value) {
            Expression::Identifier(id) => LeftoversSource::Alias(self.request(id.name.as_str())),
            Expression::StaticMemberExpression(member) => {
                let mask = subset_mask(member.property.name.as_str());
                if mask == 0 {
                    return None;
                }
                LeftoversSource::Field(self.request(&name(&member.object)?), mask)
            }
            _ => return None,
        };
        Some((source, on_true))
    }

    pub(in crate::ts) fn absence_literal(&self, expr: &Expression<'_>) -> bool {
        match unwrap_ast(expr) {
            Expression::NullLiteral(_) => true,
            Expression::Identifier(id) => self.timers.global_undefined(id),
            _ => false,
        }
    }

    pub(in crate::ts) fn apply_leftovers_guard(
        &mut self,
        guard: Option<&LeftoversGuard>,
        branch: bool,
    ) {
        let Some(guard) = guard else {
            return;
        };
        let outcome = if branch {
            &guard.when_true
        } else {
            &guard.when_false
        };
        if let (Some(sources), Some(paths)) = (outcome, self.batch_paths()) {
            for source in sources {
                match source {
                    LeftoversSource::Alias(source) => paths.no_leftovers(source),
                    LeftoversSource::Field(source, field) => {
                        paths.no_leftovers_field(source, *field)
                    }
                }
            }
        }
    }
}
