use super::{
    bind_prefix, binding_names, collect_helpers, expressions, fx_map, fx_set, import_line_at,
    recorded_call_callee, simple_callee_name, type_reference_name, walk, write_targets, Argument,
    AssignmentExpression, BindingPattern, CallExpression, CallableAssignment, CallableId,
    CallbackEscape, Expression, ForOfEscapes, ForStatementLeft, FormalParameters, FxHashMap,
    GetSpan, IdentifierReference, ImportCollector, ObjectExpression, ObjectMethodKind,
    ObjectPropertyKind, ShortCircuitOperator, Statement, ValueBinding, ValueCall, ValueExpression,
    ValueType, VariableDeclarationKind, VariableDeclarator, WrittenMemberValue,
};
pub(super) fn last_argument_is_literal(arguments: &[oxc_ast::ast::Argument<'_>]) -> bool {
    expression_is_literal(
        arguments
            .last()
            .and_then(|argument| argument.as_expression()),
    )
}

pub(super) fn expression_is_literal(expression: Option<&Expression<'_>>) -> bool {
    expression.is_some_and(literal_arguments::is_closed_literal)
}
#[path = "binding_patterns.rs"]
mod binding_patterns;
#[path = "builtin_const_bindings.rs"]
mod builtin_const_bindings;
#[path = "callback_alternatives.rs"]
mod callback_alternatives;
#[path = "contextual_callbacks.rs"]
mod contextual_callbacks;
#[path = "for_of_value_binding.rs"]
mod for_of_value_binding;
#[path = "identifier_locals.rs"]
mod identifier_locals;
#[path = "literal_arguments.rs"]
mod literal_arguments;
impl ImportCollector {
    pub(super) fn record_value_binding(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        immutable: bool,
    ) {
        if !self.collect_value_flow {
            return;
        }
        self.note_contextual_callbacks(declarator);
        if immutable {
            self.note_stable_array_binding(&declarator.id);
        }
        self.note_instance_class(declarator);
        if !immutable {
            self.note_identifier_initializer(declarator);
        }
        if let Some(init) = &declarator.init {
            self.record_callable_initializer(declarator, immutable, init);
            let value = if self
                .unreachable_value_binding_after
                .is_some_and(|cutoff| declarator.span.start >= cutoff)
            {
                ValueExpression::Unknown
            } else {
                self.value_expression(init)
            };
            if !immutable {
                self.note_callback_binding(declarator, init, &value, true);
                for name in binding_names(&declarator.id) {
                    if let Some(scope) = self.callee_binding_scope(&name) {
                        self.invalidate_value_write(scope, &name, declarator.span.start);
                    }
                }
            }
            let factory_result = matches!(&value, ValueExpression::Call(_, _))
                || matches!(&value, ValueExpression::Awaited(inner) if matches!(inner.as_ref(), ValueExpression::Call(_, _)));
            if !immutable && !factory_result {
                self.record_mutable_receiver_binding(&declarator.id, value, declarator.span.end);
                return;
            }
            if immutable {
                self.note_text_binding_origin(&declarator.id, init, declarator.span.start, &value);
                self.note_callback_binding(declarator, init, &value, false);
            }
            self.record_value_pattern(&declarator.id, value, declarator.span.start, immutable);
            if immutable {
                self.note_closed_identifier(declarator, init);
                self.note_literal_catalog_binding(&declarator.id, init, declarator.span.start);
                self.note_sql_placeholder_binding(&declarator.id, init, declarator.span.start);
                self.note_builtin_const_binding(&declarator.id, init);
                self.note_held_client_binding(&declarator.id, init);
            }
        } else if immutable {
            self.note_ambient_builtin_const_binding(declarator);
        }
    }
    pub(in super::super) fn record_value_parameters(&mut self, params: &FormalParameters<'_>) {
        if !self.collect_value_flow {
            return;
        }
        let Some(owner) = self.current_function_id() else {
            return;
        };
        let followed = self.value_flow.parameters.len();
        for (index, param) in params.items.iter().enumerate() {
            let first = self.value_flow.parameters.len();
            let (pattern, default, has_default) = match &param.pattern {
                BindingPattern::AssignmentPattern(assignment) => (
                    &assignment.left,
                    self.value_expression(&assignment.right),
                    true,
                ),
                pattern => match param.initializer.as_ref() {
                    Some(expression) => (pattern, self.value_expression(expression), true),
                    None => (pattern, ValueExpression::Unknown, false),
                },
            };
            self.record_parameter_pattern(
                pattern,
                (owner, index),
                (&default, has_default),
                self.value_flow.parameters.len(),
                Vec::new(),
            );
            if param.optional
                || param.initializer.is_some()
                || matches!(param.pattern, BindingPattern::AssignmentPattern(_))
            {
                for parameter in &self.value_flow.parameters[first..] {
                    self.value_flow
                        .non_required_parameters
                        .entry(parameter.scope)
                        .or_default()
                        .insert(parameter.name.clone());
                }
            }
            self.note_text_parameter_default(first, param, &default);
            self.note_pattern_type(first, param);
            if matches!(pattern, BindingPattern::BindingIdentifier(_)) {
                let reference = self.parameter_type_reference(param).or_else(|| {
                    self.contextual_parameter_type(params, index)
                        .filter(|_| param.initializer.is_none())
                });
                for parameter in &mut self.value_flow.parameters[first..] {
                    parameter.type_reference.clone_from(&reference);
                }
            }
        }
        self.record_table_parameters(params, owner, followed);
    }
    pub(in super::super) fn record_value_call(&mut self, call: &CallExpression<'_>) {
        if !self.collect_value_flow {
            return;
        }
        self.note_sql_append_reads(call);
        self.record_replacement_call(call);
        self.note_escaped_call(call);
        let (callee, arguments, spread_at, bound, last_argument_literal) =
            self.adapted_value_call(call);
        self.record_object_assign_providers(&callee, &arguments, &call.arguments, call.span);
        let value_call = ValueCall {
            context: self.current_function_id(),
            offset: call.span.start,
            end: call.span.end,
            source_callee: recorded_call_callee(self, call)
                .unwrap_or_else(|| "<unknown>".to_string()),
            callee,
            arguments: std::sync::Arc::new(arguments),
            last_argument_literal,
            bound,
            spread_at,
            repeated: self.repeat_depth > self.call_repeat_base,
            once: self.current_function_id() == self.module_evaluation_owner
                && self.repeat_depth == 0
                && collect_helpers::direct_arrow(&call.callee),
        };
        self.note_text_call_origins(call, &value_call);
        self.note_array_push(&value_call, true);
        self.note_closed_registry_call(call);
        self.record_finite_guard_call(call, self.value_flow.calls.len());
        if self.deferred_field_owner == Some(value_call.context) {
            self.value_flow.deferred_calls.insert(value_call.offset);
        }
        self.value_flow.calls.push(std::sync::Arc::new(value_call));
    }
    pub(in super::super) fn visit_value_return(
        &mut self,
        statement: &oxc_ast::ast::ReturnStatement<'_>,
    ) {
        self.invalidate_replacement_execution();
        if self.collect_value_flow {
            if let Some(owner) = self.current_function_id() {
                self.receiver_escapes
                    .return_offsets
                    .entry(owner)
                    .or_insert(statement.span.end);
            }
            self.note_value_return(statement);
        }
        walk::walk_return_statement(self, statement);
    }
}
include!("callable_assignment_initializers.rs");
#[path = "for_of_calls.rs"]
mod for_of_calls;
