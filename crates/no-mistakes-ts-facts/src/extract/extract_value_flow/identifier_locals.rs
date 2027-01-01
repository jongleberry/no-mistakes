//! Locals as an identifier source reads them: a `let` that no statement writes
//! again holds its initializer, as a `const` does, and `a || b` holds either
//! side. Kept apart from `bindings`, so other consumers are unaffected.
use super::super::closed_identifiers::GuardSubject;
use super::super::{
    expressions, fx_map, fx_set, BindingPattern, Expression, FxHashMap, ImportCollector,
    ValueBinding, ValueExpression, VariableDeclarationKind, VariableDeclarator,
};
use oxc_syntax::operator::LogicalOperator;
use std::sync::Arc;

impl ImportCollector {
    pub(in crate::extract) fn note_identifier_local(
        &mut self,
        kind: VariableDeclarationKind,
        ambient: bool,
        declarator: &VariableDeclarator<'_>,
    ) {
        if !self.collect_value_flow {
            return;
        }
        if self.collect_identifier_provenance
            && ambient
            && declarator
                .id
                .get_binding_identifier()
                .is_some_and(|id| id.name == "process")
        {
            let scope = self.current_lexical_scope_id();
            self.value_flow
                .identifiers
                .ambient_process_scopes
                .insert(scope);
        }
        self.note_default_origins(&declarator.id, declarator.span.start);
        let rebindable = kind == VariableDeclarationKind::Let;
        let Some(init) = &declarator.init else {
            return;
        };
        if self.collect_identifier_provenance {
            self.note_template_local(kind, &declarator.id, init);
        }
        // A `const` already has a binding unless `||` made its value opaque.
        // `var` can redeclare a parameter, so it keeps the ordinary binding.
        if kind == VariableDeclarationKind::Var || !rebindable && !logical_or(init) {
            return;
        }
        let reachable = self
            .unreachable_value_binding_after
            .is_none_or(|cutoff| declarator.span.start < cutoff);
        let value = if reachable {
            self.identifier_local_value(init)
        } else {
            ValueExpression::Unknown
        };
        self.note_text_binding_origin(&declarator.id, init, declarator.span.start, &value);
        // A `let` stays mutable here: only proofs that ask for it follow one.
        self.push_identifier_local(&declarator.id, value, declarator.span.start, !rebindable);
    }

    fn identifier_local_value(&self, expression: &Expression<'_>) -> ValueExpression {
        match expressions::unwrap_value_wrappers(expression) {
            // Either side can be the value, as with `??`.
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::Or => {
                ValueExpression::Nullish(
                    Arc::new(self.identifier_local_value(&logical.left)),
                    Arc::new(self.identifier_local_value(&logical.right)),
                )
            }
            other => self.value_expression(other),
        }
    }

    fn push_identifier_local(
        &mut self,
        pattern: &BindingPattern<'_>,
        value: ValueExpression,
        declared_at: u32,
        immutable: bool,
    ) {
        match pattern {
            BindingPattern::BindingIdentifier(identifier) => {
                let name = identifier.name.to_string();
                let scope = self
                    .callee_binding_scope(&name)
                    .unwrap_or(self.current_lexical_scope_id());
                self.value_flow.identifiers.locals.push(ValueBinding {
                    immutable,
                    owner: self.current_function_id(),
                    name,
                    scope,
                    declared_at,
                    repeated: self.repeat_depth > self.call_repeat_base,
                    invalidated_at: None,
                    mutation_contexts: fx_set(),
                    value,
                });
            }
            BindingPattern::ObjectPattern(object) => {
                let shared = Arc::new(value);
                for property in &object.properties {
                    let Some(key) = (!property.key.is_computed())
                        .then(|| crate::syntax_helpers::static_property_key_name(&property.key))
                        .flatten()
                    else {
                        continue;
                    };
                    let member = ValueExpression::Member(Arc::clone(&shared), key.to_string());
                    self.push_identifier_local(&property.value, member, declared_at, immutable);
                }
            }
            BindingPattern::AssignmentPattern(assignment) => {
                let fallback = self.value_expression(&assignment.right);
                let value = ValueExpression::Default(Arc::new(value), Arc::new(fallback));
                self.push_identifier_local(&assignment.left, value, declared_at, immutable);
            }
            BindingPattern::ArrayPattern(_) => {}
        }
    }

    /// Runs after the walk, when every write is known.
    pub(in crate::extract) fn finish_identifier_locals(&mut self) {
        let mut locals = std::mem::take(&mut self.value_flow.identifiers.locals);
        // The first write offset of each name, whether it has another, and whether
        // one writes a member. A declaration records one write at its own offset.
        let mut writes = fx_map();
        for write in &self.value_flow.identifier_writes {
            let entry = writes
                .entry((write.scope, write.name.as_str()))
                .or_insert((write.at, false, false));
            entry.1 |= entry.0 != write.at;
            entry.2 |= !write.members.is_empty();
        }
        let mut bindings = fx_map();
        for binding in &self.value_flow.bindings {
            let key = (binding.scope, binding.name.as_str(), binding.declared_at);
            bindings.entry(key).or_insert(binding);
        }
        let mut overwritten = Vec::new();
        locals.retain_mut(|local| {
            let binding = bindings.get(&(local.scope, local.name.as_str(), local.declared_at));
            if local.immutable {
                // A member write ends a `const` object's initial value.
                local.invalidated_at = binding.and_then(|binding| binding.invalidated_at);
                return true;
            }
            // A `let` holding a call result already has a binding.
            if binding.is_some() {
                return false;
            }
            let written = writes.get(&(local.scope, local.name.as_str()));
            let Some(&(at, again, member)) = written else {
                return true;
            };
            let kept = !again && at == local.declared_at;
            if !kept && !member {
                overwritten.push(local.clone());
            }
            kept
        });
        // A guard recorded during the walk found no binding for these locals.
        // The guard's scope names the declaration it checks, so a local of the
        // same name in another block never takes the guard over.
        let mut declared: FxHashMap<_, _> = locals
            .iter()
            .chain(&overwritten)
            .map(|local| ((local.scope, local.name.as_str()), local.declared_at))
            .collect();
        // A local written again is named by the initializer of its assignments.
        declared.extend(
            self.value_flow
                .identifier_writes
                .iter()
                .filter_map(|write| {
                    let initial = write.assigned.as_ref()?.initial.as_ref()?;
                    Some(((write.scope, write.name.as_str()), initial.declared_at))
                }),
        );
        for (guard, scope) in std::mem::take(&mut self.unresolved_guard_scopes) {
            let guard = &mut self.value_flow.finite_identifier_guards[guard];
            guard.subject = declared
                .get(&(scope, guard.name.as_str()))
                .filter(|&&declared_at| declared_at <= guard.from)
                .map(|&declared_at| GuardSubject::Binding { scope, declared_at });
        }
        drop(declared);
        self.value_flow.identifiers.locals = locals;
        self.value_flow.identifiers.overwritten = overwritten;
    }
}

fn logical_or(expression: &Expression<'_>) -> bool {
    matches!(
        expressions::unwrap_value_wrappers(expression),
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::Or
    )
}
