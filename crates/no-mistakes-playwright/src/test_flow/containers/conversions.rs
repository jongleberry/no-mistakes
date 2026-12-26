use super::{stored, CallExpression, Expression, References};
use oxc_ast::ast::{Argument, ArrayExpressionElement, ObjectPropertyKind};

use crate::test_flow::syntax::{forwards_handle_call, is_sync_builtin_call};

#[derive(Clone, Copy, PartialEq)]
enum Conversion {
    Json,
    Primitive,
    Read,
}

impl<'ast> References<'_, '_, 'ast> {
    // Synchronous built-ins can read properties and run conversion hooks.
    // Serializing a stored function itself does not call the function.
    pub(super) fn record_conversion(&mut self, call: &CallExpression<'ast>) {
        let callee = &call.callee;
        let kind = if callee.is_specific_member_access("JSON", "stringify") {
            Conversion::Json
        } else if callee.is_specific_id("structuredClone")
            || ["values", "entries", "assign", "fromEntries"]
                .iter()
                .any(|name| callee.is_specific_member_access("Object", name))
            || callee.is_specific_member_access("Array", "from")
        {
            Conversion::Read
        } else if callee.is_specific_id("Boolean")
            || callee.is_specific_member_access("Array", "isArray")
            || callee.is_specific_member_access("Object", "keys")
            || callee.is_specific_member_access("Object", "is")
            || forwards_handle_call(call, self.syntax.semantic)
        {
            return;
        } else {
            Conversion::Primitive
        };
        for arg in &call.arguments {
            if let Argument::SpreadElement(spread) = arg {
                self.converted(&spread.argument, kind);
            } else if let Some(value) = arg.as_expression() {
                self.converted(value, kind);
            }
        }
    }

    pub(super) fn coerce(&mut self, value: &Expression<'ast>) {
        self.converted(value, Conversion::Primitive);
    }

    fn converted(&mut self, value: &Expression<'ast>, kind: Conversion) {
        let value = value.get_inner_expression();
        match value {
            Expression::ObjectExpression(object) => {
                self.literal_member(value, None, false);
                if kind == Conversion::Json {
                    self.literal_member(value, Some("toJSON"), true);
                } else if kind == Conversion::Primitive {
                    for hook in ["toString", "valueOf"] {
                        self.literal_member(value, Some(hook), true);
                    }
                }
                for item in &object.properties {
                    match item {
                        ObjectPropertyKind::ObjectProperty(field) if kind == Conversion::Json => {
                            self.converted(&field.value, kind);
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            self.converted(&spread.argument, kind);
                        }
                        _ => {}
                    }
                }
            }
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = element {
                        self.converted(&spread.argument, kind);
                    } else if let Some(item) = element.as_expression() {
                        self.converted(item, kind);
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
            _ if stored::known_function(value, self.syntax) => {}
            _ => self.record_target(value),
        }
    }
}
