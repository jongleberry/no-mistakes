mod arguments;
mod iteration;
mod primitive;
use super::{stored, CallExpression, Expression, References};
use oxc_ast::ast::{Argument, ArrayExpressionElement, ObjectPropertyKind};

use crate::test_flow::syntax::{forwards_handle_call, is_sync_builtin_call};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Conversion {
    Json,
    Replacement,
    DeepRead,
    Primitive,
    StringHint,
    Read,
    Copy,
}

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn convert_target(&mut self, target: &oxc_ast::ast::SimpleAssignmentTarget<'ast>) {
        if let Some(member) = target.as_member_expression() {
            self.record_target(member.object());
        } else if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target
        {
            if let Some(symbol) = self.syntax.symbol(id) {
                self.facts.references.invoked_bindings.push(symbol);
                self.facts.operations.invoked_bindings.push(symbol);
            }
        } else if let Some(expr) = target.get_expression() {
            self.coerce(expr);
        }
    }

    pub(super) fn coerce(&mut self, value: &Expression<'ast>) {
        self.converted(value, Conversion::Primitive);
    }

    fn convert_object(
        &mut self,
        value: &Expression<'ast>,
        properties: &[ObjectPropertyKind<'ast>],
        kind: Conversion,
        child: Conversion,
    ) {
        if kind == Conversion::Json {
            self.literal_member(value, Some("toJSON"), true);
            if self.serialized_returns(properties) {
                return;
            }
        }
        if matches!(kind, Conversion::Primitive | Conversion::StringHint) {
            self.primitive_hooks(value, properties, kind == Conversion::StringHint);
        } else {
            self.own_getters(properties, kind == Conversion::Copy);
        }
        for item in super::members::effective_accessors(properties) {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if method.kind == oxc_ast::ast::ObjectMethodKind::Get
                        && (child != Conversion::Json
                            || !super::execution::symbol_key(&method.key))
                        && matches!(child, Conversion::Json | Conversion::DeepRead) =>
                {
                    self.convert_returns(method.value.body.as_deref(), child);
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if matches!(child, Conversion::Json | Conversion::DeepRead)
                        && (child != Conversion::Json
                            || !super::execution::symbol_key(&field.key))
                        && !prototype(field) =>
                {
                    self.converted(&field.value, child);
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    self.converted(&spread.argument, child);
                }
                _ => {}
            }
        }
    }

    pub(super) fn converted(&mut self, value: &Expression<'ast>, kind: Conversion) {
        let value = value.get_inner_expression();
        // Only the replacement root skips toJSON. Descendants serialize normally.
        let child = if kind == Conversion::Replacement {
            Conversion::Json
        } else {
            kind
        };
        match value {
            Expression::ObjectExpression(object) => {
                self.convert_object(value, &object.properties, kind, child);
            }
            Expression::ArrayExpression(array)
                if !matches!(kind, Conversion::Read | Conversion::Copy) =>
            {
                // Array.prototype.toString joins elements using string conversion.
                let child = if kind == Conversion::Primitive {
                    Conversion::StringHint
                } else {
                    child
                };
                for element in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = element {
                        self.converted(&spread.argument, child);
                    } else if let Some(item) = element.as_expression() {
                        self.converted(item, child);
                    }
                }
            }
            Expression::CallExpression(inner)
                if forwards_handle_call(inner, self.syntax.semantic) =>
            {
                for item in inner.arguments.iter().filter_map(Argument::as_expression) {
                    self.converted(item, kind);
                }
            }
            Expression::CallExpression(inner)
                if is_sync_builtin_call(inner, self.syntax.semantic) => {}
            Expression::ConditionalExpression(choice) => {
                self.converted(&choice.consequent, kind);
                self.converted(&choice.alternate, kind);
            }
            Expression::LogicalExpression(choice) => {
                self.converted(&choice.left, kind);
                self.converted(&choice.right, kind);
            }
            Expression::SequenceExpression(sequence) => {
                if let Some(last) = sequence.expressions.last() {
                    self.converted(last, kind);
                }
            }
            Expression::ArrayExpression(_) => {}
            _ if stored::known_function(value, self.syntax) => {}
            _ => self.record_target(value),
        }
    }
}

fn prototype(field: &oxc_ast::ast::ObjectProperty<'_>) -> bool {
    !field.key.is_computed() && !field.shorthand && field.key.is_specific_static_name("__proto__")
}
