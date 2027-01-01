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
