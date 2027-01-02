use super::{ast, unwrap_ts_wrappers, Expression, ScopeVisitor, SqlOutputKind, Value};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn return_output(&mut self, expr: &Expression<'_>) {
        self.emit_output(SqlOutputKind::Returned, expr);
    }

    pub(in crate::embedded::walk) fn output_node(&mut self, kind: oxc_ast::AstKind<'_>) {
        if self.outputs.is_none() {
            return;
        }
        match kind {
            oxc_ast::AstKind::CallExpression(_)
            | oxc_ast::AstKind::NewExpression(_)
            | oxc_ast::AstKind::AwaitExpression(_)
            | oxc_ast::AstKind::ThrowStatement(_)
            | oxc_ast::AstKind::TaggedTemplateExpression(_)
            | oxc_ast::AstKind::StaticMemberExpression(_)
            | oxc_ast::AstKind::ComputedMemberExpression(_) => self.note_output_throw(),
            oxc_ast::AstKind::ExportDeclaration(decl) => self.export_output(decl),
            oxc_ast::AstKind::ExportDefaultDeclaration(decl) => self.export_default_output(decl),
            _ => {}
        }
    }

    fn export_output(&mut self, decl: &ast::ExportDeclaration<'_>) {
        if let ast::Declaration::VariableDeclaration(vars) = &decl.declaration {
            for var in &vars.declarations {
                if let ast::BindingPattern::BindingIdentifier(id) = &var.id {
                    let span = var.init.as_ref().map_or(id.span, GetSpan::span);
                    self.outputs
                        .as_mut()
                        .expect("requested outputs")
                        .exports
                        .push((id.name.to_string(), span));
                }
            }
        }
    }

    fn export_default_output(&mut self, decl: &ast::ExportDefaultDeclaration<'_>) {
        if let Some(expr) = decl.declaration.as_expression() {
            self.emit_output(SqlOutputKind::Exported, expr);
        }
    }

    pub(in crate::embedded::walk) fn pending_output(&mut self, expr: &Expression<'_>) {
        let Some(state) = &mut self.outputs else {
            return;
        };
        if !state.pending.is_empty() {
            let span = expr.span();
            if let Some((kind, sink)) = state.pending.remove(&(span.start, span.end)) {
                self.capture_output(kind, sink, expr);
            }
        }
    }

    pub(super) fn capture_output(
        &mut self,
        kind: SqlOutputKind,
        span: oxc_span::Span,
        expr: &Expression<'_>,
    ) {
        if let Some(value) = self.output_value(expr, 32) {
            if kind == SqlOutputKind::Exported {
                self.outputs
                    .as_mut()
                    .expect("requested outputs")
                    .default_export = Some((span, value));
            } else {
                self.publish_output(kind, span, value);
            }
        }
    }

    pub(in crate::embedded::walk) fn bind_output(&mut self, decl: &ast::VariableDeclarator<'_>) {
        if self.outputs.is_none() {
            return;
        }
        if let (ast::BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            if self.declaring_plain_const && self.statement_parameter(init) {
                self.outputs
                    .as_mut()
                    .expect("requested outputs")
                    .statement_parameters
                    .insert(id.span.start);
            }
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
                let mut value = self.output_binding(id.name.as_str());
                let rhs = self.output_value(&assign.right, 32);
                if value.is_some() || rhs.is_some() {
                    value
                        .get_or_insert_with(Value::default)
                        .combine(&rhs.unwrap_or_default());
                }
                value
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
        let Some(state) = &mut self.outputs else {
            return;
        };
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        if member.property.name == "forEach" {
            if let Some(arg) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                state.callbacks.insert(unwrap_ts_wrappers(arg).span().start);
            }
            return;
        }
        if member.property.name == "append" {
            self.appended_output(call, member);
            return;
        }
        let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
            return;
        };
        let name = id.name.as_str();
        let state = self.outputs.as_ref().expect("requested outputs");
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

    pub(in crate::embedded::walk) fn named_output(&mut self, id: &ast::IdentifierReference<'_>) {
        if let Some(state) = &mut self.outputs {
            state.exports.push((id.name.to_string(), id.span));
        }
    }

    pub(in crate::embedded::walk) fn finish_output_exports(&mut self) {
        let Some(state) = &mut self.outputs else {
            return;
        };
        let exports = std::mem::take(&mut state.exports);
        // Default expressions capture a value, while named exports are live bindings.
        if let Some((span, mut value)) = state.default_export.take() {
            self.apply_effects(&mut value, None);
            self.publish_output(SqlOutputKind::Exported, span, value);
        }
        for (name, span) in exports {
            if let Some(value) = self.output_binding(&name) {
                self.publish_output(SqlOutputKind::Exported, span, value);
            }
        }
    }
}
