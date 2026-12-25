//! Which field an expression reads, whether an assigned value reads a name of the
//! constructor, and whether an assignment only fills a field that is still empty.

use super::{HeldFieldRead, Members};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, BinaryOperator, Expression, LogicalOperator,
    SimpleAssignmentTarget, UnaryOperator,
};

impl Members<'_> {
    /// The field that `expression` reads from this instance, directly or through a `const`.
    pub(super) fn field(&self, expression: &Expression<'_>) -> Option<HeldFieldRead> {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(HeldFieldRead {
                    name: member.property.name.to_string(),
                    at: member.span.start,
                })
            }
            Expression::PrivateFieldExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(HeldFieldRead {
                    name: format!("#{}", member.field.name),
                    at: member.span.start,
                })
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

    /// The field that an assignment target writes on this instance.
    pub(super) fn target(&self, target: &SimpleAssignmentTarget<'_>) -> Option<String> {
        match target {
            SimpleAssignmentTarget::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            SimpleAssignmentTarget::PrivateFieldExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            // `(this.pool as Pool) = next`
            _ => self.field(target.get_expression()?).map(|read| read.name),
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

    /// The declared type of the plain constructor parameter that `value` names.
    pub(super) fn parameter_type(&self, value: &Expression<'_>) -> Option<Option<String>> {
        let Expression::Identifier(identifier) = value else {
            return None;
        };
        let name = identifier.name.as_str();
        let (_, type_name) = self.parameters.iter().find(|(param, _)| param == name)?;
        (self.bindings(name) == 1).then(|| type_name.clone())
    }

    fn bindings(&self, name: &str) -> usize {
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
                fields.extend(self.field(&unary.argument).map(|read| read.name));
            }
            Expression::BinaryExpression(binary)
                if matches!(
                    binary.operator,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality
                ) =>
            {
                if nothing(&binary.right) {
                    fields.extend(self.field(&binary.left).map(|read| read.name));
                } else if nothing(&binary.left) {
                    fields.extend(self.field(&binary.right).map(|read| read.name));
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
