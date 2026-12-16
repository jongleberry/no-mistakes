mod outcomes;

pub(in crate::ts) use outcomes::LeftoversGuard;

use super::{name, unwrap_ast};
use crate::flow_index::{subset_mask, Binding, FlowIndex, Request};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::LogicalOperator::{And, Or};
use rustc_hash::FxHashSet;

#[derive(Clone, PartialEq, Eq, Hash)]
enum LeftoversSource {
    Alias(Request),
    Field(Request, u8),
    Cursor(Request),
}

impl FlowIndex {
    pub(in crate::ts) fn leftovers_guard(&self, test: &Expression<'_>) -> LeftoversGuard {
        self.leftovers_outcomes(test)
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
                    return LeftoversGuard::unknown(!self.read_only_count_filter(test));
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

    fn read_only_count_filter(&self, test: &Expression<'_>) -> bool {
        use oxc_syntax::operator::BinaryOperator::{
            GreaterEqualThan, GreaterThan, LessEqualThan, LessThan, StrictEquality,
            StrictInequality,
        };
        let Expression::BinaryExpression(expr) = unwrap_ast(test) else {
            return false;
        };
        if !matches!(
            expr.operator,
            GreaterEqualThan
                | GreaterThan
                | LessEqualThan
                | LessThan
                | StrictEquality
                | StrictInequality
        ) {
            return false;
        }
        [(&expr.left, &expr.right), (&expr.right, &expr.left)]
            .into_iter()
            .any(|(field, literal)| {
                let Expression::StaticMemberExpression(member) = unwrap_ast(field) else {
                    return false;
                };
                matches!(member.property.name.as_str(), "Count" | "ScannedCount")
                    && matches!(unwrap_ast(literal), Expression::NumericLiteral(_))
                    && name(&member.object)
                        .and_then(|id| self.binding(&id))
                        .is_some_and(|value| {
                            matches!(value, Binding::Call(_) | Binding::ResponseAlternatives(_))
                        })
            })
    }

    fn leftovers_test(&self, test: &Expression<'_>) -> Option<(LeftoversSource, bool)> {
        use oxc_syntax::operator::BinaryOperator::{StrictEquality, StrictInequality};
        let test = unwrap_ast(test);
        let (value, on_true) = match test {
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_) => (test, false),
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
            Expression::StaticMemberExpression(member)
                if member.property.name == "LastEvaluatedKey" =>
            {
                LeftoversSource::Cursor(self.request(&name(&member.object)?))
            }
            Expression::StaticMemberExpression(member) => {
                let mask = subset_mask(member.property.name.as_str());
                if mask == 0 {
                    return None;
                }
                LeftoversSource::Field(self.request(&name(&member.object)?), mask)
            }
            Expression::ComputedMemberExpression(member)
                if member
                    .static_property_name()
                    .is_some_and(|key| key == "LastEvaluatedKey") =>
            {
                LeftoversSource::Cursor(self.request(&name(&member.object)?))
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

    pub(in crate::ts) fn apply_leftovers_guard(&mut self, guard: &LeftoversGuard, branch: bool) {
        let outcome = if branch {
            &guard.when_true
        } else {
            &guard.when_false
        };
        for source in outcome.iter().flatten() {
            match source {
                LeftoversSource::Cursor((id, _)) => {
                    if let Some(crate::flow_index::Binding::Call(call)) = self.binding(id) {
                        self.mutations.entry(call).or_default().cursor_absent = true;
                    }
                }
                LeftoversSource::Alias(source) => {
                    if let Some(paths) = self.batch_paths() {
                        paths.no_leftovers(source);
                    }
                }
                LeftoversSource::Field(source, field) => {
                    if let Some(paths) = self.batch_paths() {
                        paths.no_leftovers_field(source, *field);
                    }
                }
            }
        }
    }
}
