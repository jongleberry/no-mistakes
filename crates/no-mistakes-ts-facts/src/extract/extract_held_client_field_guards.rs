//! Which field an expression reads, whether an assigned value reads a name of the
//! constructor, and whether an assignment only fills a field that is still empty.

use super::Members;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, BinaryOperator, Expression, LogicalOperator,
    UnaryOperator,
};

impl Members<'_> {
    /// The field that `expression` reads from this instance, directly or through a `const`.
    pub(super) fn field(&self, expression: &Expression<'_>) -> Option<String> {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            Expression::PrivateFieldExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            Expression::Identifier(identifier) => self
                .aliases
                .iter()
                .rev()
                .find(|(name, _)| name == identifier.name.as_str())
                .and_then(|(_, field)| field.clone()),
            _ => None,
        }
    }

    /// A value is read again at class scope, where a name of the constructor would be
    /// taken for the module's name. A plain parameter on its own is handled before this.
    pub(super) fn reads_local(&self, value: &Expression<'_>) -> bool {
        match unwrap_ts_wrappers(value) {
            Expression::Identifier(identifier) => self.bindings(identifier.name.as_str()) > 0,
            Expression::StaticMemberExpression(member) => self.reads_local(&member.object),
            Expression::ComputedMemberExpression(member) => self.reads_local(&member.object),
            Expression::PrivateFieldExpression(member) => self.reads_local(&member.object),
            Expression::CallExpression(call) => self.reads_local(&call.callee),
            Expression::NewExpression(new) => self.reads_local(&new.callee),
            Expression::AwaitExpression(wait) => self.reads_local(&wait.argument),
            Expression::LogicalExpression(logical) => {
                self.reads_local(&logical.left) || self.reads_local(&logical.right)
            }
            Expression::ConditionalExpression(choice) => {
                self.reads_local(&choice.consequent) || self.reads_local(&choice.alternate)
            }
            _ => false,
        }
    }

    pub(super) fn bindings(&self, name: &str) -> usize {
        self.aliases
            .iter()
            .filter(|(alias, _)| alias == name)
            .count()
    }

    /// Whether `assignment` to `field` never replaces what the field already holds.
    pub(super) fn lazy(&self, field: &str, assignment: &AssignmentExpression<'_>) -> bool {
        matches!(
            assignment.operator,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr
        ) || self.empty.iter().any(|empty| empty == field)
    }

    /// The fields that are empty whenever `test` holds.
    pub(super) fn empty_when(&self, test: &Expression<'_>, fields: &mut Vec<String>) {
        match unwrap_ts_wrappers(test) {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                fields.extend(self.field(&unary.argument));
            }
            Expression::BinaryExpression(binary)
                if matches!(
                    binary.operator,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality
                ) =>
            {
                if nothing(&binary.right) {
                    fields.extend(self.field(&binary.left));
                } else if nothing(&binary.left) {
                    fields.extend(self.field(&binary.right));
                }
            }
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                self.empty_when(&logical.left, fields);
                self.empty_when(&logical.right, fields);
            }
            _ => {}
        }
    }
}

fn nothing(expression: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expression) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}
