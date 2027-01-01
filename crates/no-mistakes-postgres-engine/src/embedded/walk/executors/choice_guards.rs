//! Truthiness guards that make one arm of an executor choice non-absent.
use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};
use oxc_ast::ast::UnaryOperator;

impl ScopeVisitor<'_> {
    pub(super) fn choice_guard_covers(
        &self,
        test: &Expression<'_>,
        arm: &Expression<'_>,
        consequent: bool,
    ) -> bool {
        if self.same_choice_value(test, arm) {
            return consequent;
        }
        let Expression::UnaryExpression(unary) = unwrap_ts_wrappers(test) else {
            return false;
        };
        unary.operator == UnaryOperator::LogicalNot
            && self.same_choice_value(&unary.argument, arm)
            && !consequent
    }

    pub(super) fn present_choice_arm(&self, value: &Expression<'_>) -> bool {
        let value = unwrap_ts_wrappers(value);
        let factory = match value {
            Expression::AwaitExpression(awaited) => self.factory_call(&awaited.argument),
            Expression::CallExpression(_) => self.factory_call(value),
            _ => None,
        };
        factory.is_some_and(|choice| choice.evidence)
            || (self.proven_executor(value) && !self.namespace_expression(value))
    }

    pub(in crate::embedded::walk) fn push_choice_truthy_guard(
        &mut self,
        test: &Expression<'_>,
        positive: bool,
    ) -> usize {
        let before = self.choice_truthy_guards.len();
        if let Some(key) = self.choice_truthy_key(test, positive) {
            self.choice_truthy_guards.push(key);
        }
        before
    }

    pub(in crate::embedded::walk) fn pop_choice_truthy_guards(&mut self, before: usize) {
        self.choice_truthy_guards.truncate(before);
    }

    pub(in crate::embedded::walk) fn choice_truthy_guarded(&self, value: &Expression<'_>) -> bool {
        let Expression::Identifier(id) = unwrap_ts_wrappers(value) else {
            return false;
        };
        let name = id.name.as_str();
        self.capture_scope(name).is_some_and(|scope| {
            self.choice_truthy_guards
                .iter()
                .any(|(guard_scope, guard)| *guard_scope == scope && guard == name)
        })
    }

    fn choice_truthy_key(&self, test: &Expression<'_>, positive: bool) -> Option<(u32, String)> {
        match unwrap_ts_wrappers(test) {
            Expression::Identifier(id) if positive => {
                let name = id.name.as_str();
                Some((self.capture_scope(name)?, name.to_string()))
            }
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                self.choice_truthy_key(&unary.argument, !positive)
            }
            _ => None,
        }
    }

    fn same_choice_value(&self, left: &Expression<'_>, right: &Expression<'_>) -> bool {
        self.choice_value_key(left)
            .is_some_and(|key| Some(key) == self.choice_value_key(right))
    }

    fn choice_value_key(&self, value: &Expression<'_>) -> Option<(u32, Vec<String>)> {
        let value = unwrap_ts_wrappers(value);
        let Expression::ChainExpression(chain) = value else {
            return self.parameter_path(value);
        };
        let member = chain.expression.member_expression()?;
        let key = member.static_property_name()?.as_str()?;
        let (start, mut path) = self.parameter_path(member.object())?;
        path.push(key.to_owned());
        Some((start, path))
    }
}
