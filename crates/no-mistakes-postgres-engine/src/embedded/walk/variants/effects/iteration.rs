//! Synchronous iteration callbacks, whose effects the walk cannot order.

use super::super::super::ScopeVisitor;
use super::super::ValueKind;
use super::Effects;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::Visit;

impl ScopeVisitor<'_> {
    /// A synchronous iteration callback may run its helper calls any number of
    /// times. The walk cannot order those mutations, so every builder they
    /// touch loses its proven prefix.
    pub(in crate::embedded::walk) fn forget_iterated_callback_effects(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        if !matches!(
            member.property.name.as_str(),
            "every"
                | "filter"
                | "find"
                | "findIndex"
                | "flatMap"
                | "forEach"
                | "map"
                | "reduce"
                | "reduceRight"
                | "some"
        ) {
            return;
        }
        let Some(callback) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return;
        };
        let mut effects = Effects {
            visitor: self,
            found: false,
            prefixes: Some(Vec::new()),
            identities: None,
            uncertain: false,
            captured: true,
        };
        match unwrap_ts_wrappers(callback) {
            Expression::ArrowFunctionExpression(arrow) => {
                if let Some(expression) = arrow.body.as_expression() {
                    effects.visit_expression(expression);
                }
                if let Some(body) = arrow.body.as_function_body() {
                    for statement in &body.statements {
                        effects.visit_statement(statement);
                    }
                }
            }
            Expression::FunctionExpression(function) => {
                if let Some(body) = function.body.as_deref() {
                    for statement in &body.statements {
                        effects.visit_statement(statement);
                    }
                }
            }
            _ => {
                self.forget_reference_callback_builders(call.span.start, callback);
                return;
            }
        }
        for (name, identity, scope) in effects.prefixes.unwrap() {
            if let Some(scope) = scope {
                self.apply_builder_effect(name, identity, None, false, true, scope);
            } else {
                self.mark_dynamic(&name);
            }
        }
    }

    /// A reference callback reaches only the builders its definition can close
    /// over. An imported or global one closes over nothing in this file; a
    /// module-level one reaches module scope alone; only a nested one may
    /// capture the builders of the frames around it.
    fn forget_reference_callback_builders(&mut self, position: u32, callback: &Expression<'_>) {
        let Expression::Identifier(identifier) = unwrap_ts_wrappers(callback) else {
            self.forget_captured_callback_builders(position, usize::MAX);
            return;
        };
        let name = identifier.name.as_str();
        // An imported or ambient callback is defined outside this file, so it
        // cannot close over anything declared here.
        if self.functions.declared_elsewhere(name) {
            return;
        }
        // A top-level function closes over module scope alone; only a nested
        // binding may capture the frames around the call.
        let scopes_through = if self.binds_at_top_level(name, position) {
            0
        } else {
            usize::MAX
        };
        self.forget_captured_callback_builders(position, scopes_through);
    }

    /// A callback the walk cannot inspect may close over builders in the
    /// scopes its definition nests in. Iteration makes the ordering and
    /// repetition of those effects unknown.
    fn forget_captured_callback_builders(&mut self, position: u32, scopes_through: usize) {
        let mut effects = Vec::new();
        for (index, scope) in self.scopes.iter().enumerate() {
            if index > scopes_through {
                break;
            }
            for (name, binding) in scope {
                let sql = binding.sql_builder
                    || binding.builder_identity.is_some()
                    || binding.variants.as_ref().is_some_and(|values| {
                        values.iter().any(|value| value.value == ValueKind::Sql)
                    });
                // Only a binding a nested function mutates, rebinds, or passes
                // onward can lose its prefix to the callback; a builder the
                // function merely reads or interpolates keeps it.
                if sql && self.capture_mutated(name, position) {
                    effects.push((name.clone(), binding.builder_identity, index));
                }
            }
        }
        for (name, identity, scope) in effects {
            self.apply_builder_effect(name, identity, None, false, true, scope);
        }
    }
}
