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
}

impl<'ast> References<'_, '_, 'ast> {
    // Synchronous built-ins can read properties and run conversion hooks.
    // Serializing a stored function itself does not call the function.
    pub(super) fn record_conversion(&mut self, call: &CallExpression<'ast>) {
        let callee = &call.callee;
        if callee.is_specific_member_access("Object", "getOwnPropertyDescriptor")
            || callee.is_specific_member_access("Object", "hasOwn")
        {
            if let Some(key) = call.arguments.get(1).and_then(Argument::as_expression) {
                self.converted(key, Conversion::StringHint);
            }
            return;
        }
        if callee.is_specific_member_access("Array", "from") {
            if let Some(input) = call.arguments.first().and_then(Argument::as_expression) {
                self.iterate(input);
                self.array_like(input);
            }
            return;
        }
        if let Some(first) = call.arguments.first().and_then(Argument::as_expression) {
            if callee.is_specific_member_access("String", "raw") {
                self.raw_template(first);
            }
            if callee.is_specific_member_access("Object", "fromEntries") {
                self.iterate(first);
                self.entry_keys(first);
            } else if callee.is_specific_member_access("Object", "assign")
                && call.arguments.len() > 1
            {
                self.assign_keys(first, &call.arguments[1..]);
            }
        }
        let kind = if callee.is_specific_member_access("JSON", "stringify") {
            Conversion::Json
        } else if callee.is_specific_id("String") {
            Conversion::StringHint
        } else if callee.is_specific_id("structuredClone") {
            Conversion::DeepRead
        } else if ["values", "entries", "assign", "fromEntries"]
            .iter()
            .any(|name| callee.is_specific_member_access("Object", name))
        {
            Conversion::Read
        } else if crate::test_flow::syntax::inert_predicate(callee)
            || forwards_handle_call(call, self.syntax.semantic)
        {
            return;
        } else {
            Conversion::Primitive
        };
        let skip = usize::from(callee.is_specific_member_access("Object", "assign"));
        for arg in call.arguments.iter().skip(skip) {
            if let Argument::SpreadElement(spread) = arg {
                self.converted(&spread.argument, kind);
            } else if let Some(value) = arg.as_expression() {
                self.converted(value, kind);
            }
        }
    }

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

    pub(super) fn iterate(&mut self, value: &Expression<'ast>) {
        match value.get_inner_expression() {
            // The iterator yields array elements without calling them.
            Expression::ArrayExpression(_) => {}
            Expression::ObjectExpression(object) => {
                self.literal_member(value.get_inner_expression(), Some("Symbol.iterator"), true);
                for item in &object.properties {
                    if let ObjectPropertyKind::SpreadProperty(spread) = item {
                        self.iterate(&spread.argument);
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                self.iterate(&choice.consequent);
                self.iterate(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.iterate(&choice.left);
                self.iterate(&choice.right);
            }
            Expression::CallExpression(call) if matches!(call.callee.get_inner_expression(), Expression::FunctionExpression(func) if func.generator) => {
                self.record_target(&call.callee)
            }
            other => self.record_target(other),
        }
    }

    pub(super) fn coerce(&mut self, value: &Expression<'ast>) {
        self.converted(value, Conversion::Primitive);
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
                if kind == Conversion::Json {
                    self.literal_member(value, Some("toJSON"), true);
                    if self.serialized_returns(&object.properties) {
                        return;
                    }
                }
                if matches!(kind, Conversion::Primitive | Conversion::StringHint) {
                    self.primitive_hooks(value, &object.properties, kind == Conversion::StringHint);
                } else {
                    self.literal_member(value, None, false);
                }
                for item in &object.properties {
                    match item {
                        ObjectPropertyKind::MethodProperty(method)
                            if method.kind == oxc_ast::ast::ObjectMethodKind::Get
                                && matches!(child, Conversion::Json | Conversion::DeepRead) =>
                        {
                            self.convert_returns(method.value.body.as_deref(), child);
                        }
                        ObjectPropertyKind::ObjectProperty(field)
                            if matches!(child, Conversion::Json | Conversion::DeepRead) =>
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
            Expression::ArrayExpression(array) if kind != Conversion::Read => {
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
