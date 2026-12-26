use super::{builtins, CallbackParamFinder};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};

impl CallbackParamFinder<'_, '_> {
    // Knowing a receiver is an array says nothing about the methods of its
    // elements. Only carry value provenance through reads of plain data.
    pub(super) fn value_receiver(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::ArrayExpression(_) => true,
            Expression::CallExpression(call) if array_result(call, self.semantic) => true,
            _ => self.plain_value(expr),
        }
    }

    pub(super) fn track_assignment(
        &mut self,
        assign: &oxc_ast::ast::AssignmentExpression<'_>,
        symbols: Vec<oxc_semantic::SymbolId>,
    ) {
        // A property write can change data visible through any alias. Binding
        // stability alone cannot prove a later method is still a value method.
        if !matches!(
            assign.left,
            oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(_)
        ) && !self.plain_value(&assign.right)
        {
            self.value_params.clear();
        }
        if self.expr_tracks_handle(&assign.right) {
            self.track_symbols(&assign.right, symbols);
        }
    }

    pub(super) fn plain_value(&self, expression: &Expression<'_>) -> bool {
        let mut expr = expression.get_inner_expression();
        loop {
            expr = match expr {
                Expression::Identifier(id) => return self.ident_in(id, &self.value_params),
                Expression::ObjectExpression(object) => {
                    return object.properties.iter().all(|item| match item {
                        ObjectPropertyKind::ObjectProperty(field) => {
                            !field.key.is_computed()
                                && !field.key.is_specific_static_name("__proto__")
                                && self.plain_value(&field.value)
                        }
                        // Spreads can read getters. A method can be toJSON or valueOf.
                        _ => false,
                    });
                }
                Expression::ArrayExpression(array) => {
                    return array.elements.iter().all(|item| {
                        item.as_expression()
                            .is_some_and(|value| self.plain_value(value))
                    });
                }
                // A forwarding built-in preserves any user code on the input.
                // Being synchronous does not make its output plain data.
                Expression::CallExpression(call)
                    if builtins::forwards_handle_call(call, self.semantic) =>
                {
                    return call.arguments.iter().all(|item| {
                        item.as_expression()
                            .is_some_and(|value| self.plain_value(value))
                    });
                }
                Expression::StaticMemberExpression(member) => &member.object,
                Expression::ComputedMemberExpression(member) => &member.object,
                Expression::CallExpression(call) if maps_state_read(call) => return true,
                Expression::CallExpression(call) => &call.callee,
                _ => return expr.is_literal(),
            }
            .get_inner_expression();
        }
    }

    // Serialization, coercion, iteration and copying can execute toJSON,
    // valueOf, iterators or getters even without an explicit callback.
    pub(super) fn builtin_may_invoke_user_code(&self, call: &CallExpression<'_>) -> bool {
        if !builtins::is_sync_builtin_call(call, self.semantic)
            || inert_predicate(&call.callee)
            || (call.callee.is_specific_member_access("Object", "freeze")
                && matches!(
                    call.arguments.first(),
                    Some(Argument::ObjectExpression(_) | Argument::ArrayExpression(_))
                ))
        {
            return false;
        }
        call.arguments.iter().any(|arg| {
            let value = match arg {
                Argument::SpreadElement(spread) => &spread.argument,
                _ => {
                    let Some(value) = arg.as_expression() else {
                        return false;
                    };
                    value
                }
            };
            self.expr_tracks_handle(value) && !self.plain_value(value)
        })
    }
}

fn array_result(call: &CallExpression<'_>, semantic: &oxc_semantic::Semantic<'_>) -> bool {
    builtins::is_sync_builtin_call(call, semantic)
        && matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "of" | "from" | "values" | "entries" | "keys"))
}

fn maps_state_read(call: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    if member.property.name != "map"
        || !matches!(
            member.object.get_inner_expression(),
            Expression::ArrayExpression(_)
        )
    {
        return false;
    }
    let Some(Argument::ArrowFunctionExpression(mapper)) = call.arguments.first() else {
        return false;
    };
    matches!(mapper.body.as_expression(), Some(Expression::CallExpression(read))
        if matches!(read.callee.get_inner_expression(), Expression::StaticMemberExpression(method)
            if crate::test_flow::containers::is_state_read(method.property.name.as_str())))
}

pub(in crate::test_flow) fn inert_predicate(callee: &Expression<'_>) -> bool {
    [
        "getOwnPropertyNames",
        "getOwnPropertySymbols",
        "getOwnPropertyDescriptors",
        "getPrototypeOf",
        "isFrozen",
        "isSealed",
        "isExtensible",
        "keys",
    ]
    .iter()
    .any(|name| callee.is_specific_member_access("Object", name))
        || callee.is_specific_id("Boolean")
        || callee.is_specific_member_access("Array", "isArray")
        || callee.is_specific_member_access("Object", "is")
        || ["isNaN", "isFinite", "isInteger", "isSafeInteger"]
            .iter()
            .any(|name| callee.is_specific_member_access("Number", name))
}
