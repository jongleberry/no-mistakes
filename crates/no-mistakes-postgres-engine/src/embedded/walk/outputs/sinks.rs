use super::{ast, unwrap_ts_wrappers, Expression, ScopeVisitor, SqlOutputKind, Value};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn return_output(&mut self, expr: &Expression<'_>) {
        self.emit_output(SqlOutputKind::Returned, expr);
    }

    pub(in crate::embedded::walk) fn output_node(&mut self, kind: oxc_ast::AstKind<'_>) {
        if self.outputs.is_none() {
            return;
        }
        match kind {
            oxc_ast::AstKind::ExportDeclaration(decl) => self.export_output(decl),
            oxc_ast::AstKind::ExportDefaultDeclaration(decl) => self.export_default_output(decl),
            _ => {}
        }
    }

    fn export_output(&mut self, decl: &ast::ExportDeclaration<'_>) {
        if let ast::Declaration::VariableDeclaration(vars) = &decl.declaration {
            for var in &vars.declarations {
                if let Some(init) = &var.init {
                    self.emit_output(SqlOutputKind::Exported, init);
                }
            }
        }
    }

    fn export_default_output(&mut self, decl: &ast::ExportDefaultDeclaration<'_>) {
        if let Some(expr) = decl.declaration.as_expression() {
            self.emit_output(SqlOutputKind::Exported, expr);
        }
    }

    pub(in crate::embedded::walk) fn execution_output(
        &mut self,
        call: &ast::CallExpression<'_>,
        expr: &Expression<'_>,
    ) {
        if let Some(value) = self.output_value(expr, 32) {
            self.outputs
                .as_mut()
                .expect("requested outputs")
                .facts
                .executions
                .insert(
                    (call.span.start, call.span.end),
                    value.helpers.into_iter().collect(),
                );
        }
    }

    pub(in crate::embedded::walk) fn note_output_parameter(
        &mut self,
        param: &ast::FormalParameter<'_>,
    ) {
        if let (Some(state), ast::BindingPattern::BindingIdentifier(id)) =
            (&mut self.outputs, &param.pattern)
        {
            state.parameters.insert(id.span.start);
        }
    }

    fn store_output(&mut self, name: &str, value: Option<Value>) {
        let Some(scope) = self.capture_scope(name) else {
            return;
        };
        let bindings = &mut self.outputs.as_mut().expect("requested outputs").bindings;
        if let Some(value) = value {
            bindings
                .entry(scope)
                .or_default()
                .insert(name.into(), value);
        } else if let Some(values) = bindings.get_mut(&scope) {
            values.remove(name);
        }
    }

    pub(in crate::embedded::walk) fn bind_output(&mut self, decl: &ast::VariableDeclarator<'_>) {
        if self.outputs.is_none() {
            return;
        }
        if let (ast::BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            self.store_output(id.name.as_str(), self.output_value(init, 32));
        }
    }

    pub(in crate::embedded::walk) fn assign_output(
        &mut self,
        assign: &ast::AssignmentExpression<'_>,
    ) {
        if self.outputs.is_none() {
            return;
        }
        if let ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            let value = if assign.operator == ast::AssignmentOperator::Assign {
                self.output_value(&assign.right, 32)
            } else {
                None
            };
            self.store_output(id.name.as_str(), value);
        } else {
            super::resolve::functions::reassigned::for_each_assigned_name(
                &assign.left,
                &mut |name| self.store_output(name, None),
            );
        }
    }

    pub(in crate::embedded::walk) fn output_call(&mut self, call: &ast::CallExpression<'_>) {
        let Some(state) = &self.outputs else {
            return;
        };
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
            return;
        };
        let name = id.name.as_str();
        let Some(binding) = self.binding(name) else {
            return;
        };
        if member.property.name == "push"
            && binding
                .value_identity
                .is_some_and(|key| state.parameters.contains(&(key.get() - 1)))
        {
            for arg in &call.arguments {
                if let Some(expr) = arg.as_expression() {
                    self.emit_output(SqlOutputKind::Pushed, expr);
                }
            }
        }
    }

    pub(in crate::embedded::walk) fn output_link(
        &mut self,
        name: &str,
        call: &ast::CallExpression<'_>,
    ) {
        if self.outputs.is_none() || self.append_crosses_function(name) {
            return;
        }
        if let Some(mut value) = self.output_binding(name) {
            self.append_output(&mut value, call, 32);
            self.store_output(name, Some(value));
        }
    }

    pub(in crate::embedded::walk) fn named_output(&mut self, id: &ast::IdentifierReference<'_>) {
        if self.outputs.is_some() {
            if let Some(value) = self.output_binding(id.name.as_str()) {
                self.publish_output(SqlOutputKind::Exported, id.span, value);
            }
        }
    }
}
