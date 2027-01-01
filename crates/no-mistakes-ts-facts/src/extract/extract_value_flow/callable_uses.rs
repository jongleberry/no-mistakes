use super::{fx_map, Expression, ImportCollector};

impl ImportCollector {
    // Register before visiting closures that can capture a later declaration.
    pub(in super::super) fn register_paired_objects(
        &mut self,
        statements: &[super::Statement<'_>],
    ) {
        if !self.collect_value_flow {
            return;
        }
        let scope = self.current_lexical_scope_id();
        for statement in statements {
            let super::Statement::VariableDeclaration(decl) = statement else {
                continue;
            };
            if decl.kind != super::VariableDeclarationKind::Const {
                continue;
            }
            for binding in &decl.declarations {
                let super::BindingPattern::BindingIdentifier(id) = &binding.id else {
                    continue;
                };
                let Some(Expression::LogicalExpression(init)) = binding
                    .init
                    .as_ref()
                    .map(super::expressions::unwrap_value_wrappers)
                else {
                    continue;
                };
                if init.operator == oxc_ast::ast::LogicalOperator::Coalesce
                    && matches!(
                        super::expressions::unwrap_value_wrappers(&init.right),
                        Expression::ObjectExpression(_)
                    )
                {
                    self.value_flow
                        .callbacks
                        .paired_object_reads
                        .entry(scope)
                        .or_default()
                        .entry(id.name.to_string())
                        .or_default();
                }
            }
        }
    }

    pub(in super::super) fn note_paired_object_read(
        &mut self,
        id: &super::IdentifierReference<'_>,
    ) {
        if self.value_flow.callbacks.paired_object_reads.is_empty() {
            return;
        }
        let name = id.name.as_str();
        let Some(scope) = self.callee_binding_scope(name) else {
            return;
        };
        if let Some(reads) = self
            .value_flow
            .callbacks
            .paired_object_reads
            .get_mut(&scope)
            .and_then(|names| names.get_mut(name))
            .filter(|reads| reads.len() < 3)
        {
            reads.push(id.span.start);
        }
    }

    pub(in super::super) fn record_callable_value_use(&mut self, expression: &Expression<'_>) {
        if self.collect_recursion_facts {
            self.record_imported_recursion_value(expression);
        }
        if !self.collect_value_flow {
            return;
        }
        let Expression::Identifier(identifier) = expression else {
            return;
        };
        if self.bare_callable_callee == Some(identifier.span.start) {
            return;
        }
        if self.is_mutable_module_binding(identifier.name.as_str())
            && self.callee_binding_scope(identifier.name.as_str()) == Some(0)
        {
            self.callable_assignment_state
                .as_mut()
                .expect("mutable module state")
                .uses
                .insert((0, identifier.name.to_string()));
        }
        self.record_callable_name_value_use(identifier.name.as_str());
    }

    pub(in super::super) fn record_callable_name_value_use(&mut self, name: &str) {
        if !self.collect_value_flow {
            return;
        }
        let name = name.split('.').next().unwrap_or(name);
        if !self.has_local_function_scope(name) {
            return;
        }
        let scope = self
            .callee_binding_scope(name)
            .expect("local callable binding scope");
        let uses = self
            .value_flow
            .callable_value_uses
            .get_or_insert_with(|| std::sync::Arc::new(fx_map()));
        if !std::sync::Arc::make_mut(uses)
            .entry(scope)
            .or_default()
            .insert(name.to_string())
        {
            self.value_flow
                .callbacks
                .reused_callables
                .entry(scope)
                .or_default()
                .insert(name.to_string());
        }
    }
}
