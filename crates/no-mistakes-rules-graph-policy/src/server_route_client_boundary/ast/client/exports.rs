use super::{is_client_factory_member, is_client_method_name, ClientHttpVisitor};
use no_mistakes_core::codebase::ts_source::facts::react_analysis::ClientKind;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};

impl ClientHttpVisitor<'_> {
    pub(super) fn record_default(&mut self, decl: &oxc_ast::ast::ExportDefaultDeclaration<'_>) {
        if let Some(expr) = decl.declaration.as_expression() {
            self.exported_value("default", expr);
        } else if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) =
            &decl.declaration
        {
            self.record_function("default", f);
        }
    }

    pub(super) fn record_function(&mut self, name: &str, f: &oxc_ast::ast::Function<'_>) {
        if self.scopes.module_scope() && !f.r#async && !f.generator {
            if let Some(body) = &f.body {
                self.register_factory(name, body.span.start);
            }
        }
    }

    pub(super) fn client_value(&self, expr: &Expression<'_>) -> Option<bool> {
        if let Expression::ConditionalExpression(choice) = expr.get_inner_expression() {
            let left = self.client_expr(&choice.consequent);
            let right = self.client_expr(&choice.alternate);
            return (left || right).then_some(left && right);
        }
        self.client_expr(expr).then(|| !self.uncertain_expr(expr))
    }

    pub(super) fn exported_value(&mut self, name: &str, init: &Expression<'_>) {
        let factory = match init.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
                oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) => {
                    return self.register_factory(name, body.span.start);
                }
                _ => return self.register_factory(name, arrow.span.start),
            },
            Expression::FunctionExpression(function) => {
                return self.record_function(name, function)
            }
            _ if self.client_factory_method_expr(init) => Some(true),
            _ => None,
        };
        if let Some(certain) = factory {
            self.exports
                .push((name.into(), ClientKind::Factory, certain));
        } else if let Some(certain) = self.client_value(init) {
            self.exports
                .push((name.into(), ClientKind::Client, certain));
        } else if let Expression::CallExpression(call) = init.get_inner_expression() {
            if let Expression::Identifier(id) = call.callee.get_inner_expression() {
                self.results
                    .push((name.into(), id.name.to_string(), ClientKind::Client));
            }
        }
    }

    pub(super) fn register_export_initializer(&mut self, decl: &VariableDeclarator<'_>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            if self.scopes.module_scope() {
                self.exported_value(id.name.as_str(), init);
            }
        }
    }

    pub(super) fn record_binding(&mut self, decl: &VariableDeclarator<'_>, init: &Expression<'_>) {
        for name in super::binding_names(&decl.id) {
            self.scopes.clear_result(&name, self.in_var_declaration);
        }
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            return;
        };
        if let Some(origin) = self.factory_call(init) {
            self.scopes
                .bind_result(id.name.to_string(), origin, self.in_var_declaration);
        }
    }

    fn factory_call(&self, expr: &Expression<'_>) -> Option<(String, ClientKind)> {
        let Expression::CallExpression(call) = expr.get_inner_expression() else {
            return None;
        };
        let (object, kind) = match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(m)
                if is_client_factory_member(m.property.name.as_str()) =>
            {
                (m.object.get_inner_expression(), ClientKind::Client)
            }
            id @ Expression::Identifier(_) => (id, ClientKind::Factory),
            callee => {
                use no_mistakes_core::ast::namespace_path::{receiver, SEPARATOR};
                let (root, _, members) = receiver(callee)?;
                return (!self.is_shadowed_name(root))
                    .then(|| (format!("{root}{SEPARATOR}{members}"), ClientKind::Factory));
            }
        };
        let Expression::Identifier(id) = object else {
            return None;
        };
        (!self.is_shadowed_name(&id.name) || self.scopes.targets_module(&id.name))
            .then(|| (id.name.to_string(), kind))
    }

    pub(super) fn pending_client(
        &self,
        expr: &Expression<'_>,
    ) -> Option<Vec<(String, ClientKind)>> {
        let member = expr.get_inner_expression().as_member_expression()?;
        let method = no_mistakes_core::ast::member_property_name(member)?;
        if !is_client_method_name(&method) {
            return None;
        }
        let object = member.object().get_inner_expression();
        let Expression::Identifier(id) = object else {
            use no_mistakes_core::ast::namespace_path::{receiver, SEPARATOR};
            if let Some((root, _, members)) = receiver(object) {
                return (!self.is_shadowed_name(root))
                    .then(|| vec![(format!("{root}{SEPARATOR}{members}"), ClientKind::Client)]);
            }
            return self.factory_call(object).map(|origin| vec![origin]);
        };
        self.scopes.result(&id.name).map(<[_]>::to_vec).or_else(|| {
            (!self.is_shadowed_name(&id.name))
                .then(|| vec![(id.name.to_string(), ClientKind::Client)])
        })
    }
}

#[derive(Default)]
pub(super) struct CommonJs {
    pending: std::collections::HashMap<u32, String>,
    values: Vec<(String, ClientKind, bool)>,
    factories: Vec<(String, String)>,
}

impl ClientHttpVisitor<'_> {
    pub(super) fn index_exports(&mut self, program: &oxc_ast::ast::Program<'_>) {
        use oxc_span::GetSpan;
        let Some(boundary) = self.boundary else {
            return;
        };
        for (name, value) in no_mistakes_ts_facts::commonjs::exports(program, boundary.scope) {
            let name = if name == "*" { "default".into() } else { name };
            self.commonjs.pending.insert(value.span().start, name);
        }
    }

    // Capture the value at the export, before subsequent writes to the local.
    pub(super) fn capture_export(&mut self, expr: &Expression<'_>) {
        use oxc_span::GetSpan;
        if self.commonjs.pending.is_empty() {
            return;
        }
        let Some(name) = self.commonjs.pending.remove(&expr.span().start) else {
            return;
        };
        if let Some(certain) = self.client_value(expr) {
            self.commonjs
                .values
                .push((name, ClientKind::Client, certain));
            return;
        }
        let local = match expr {
            Expression::Identifier(id) => id.name.to_string(),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                let key = format!("module.exports.{name}");
                self.exported_value(&key, expr);
                key
            }
            _ => return,
        };
        self.commonjs.factories.push((name, local));
    }

    pub(super) fn commonjs_exports(&mut self) -> Vec<(String, ClientKind, bool)> {
        for (name, local) in self.commonjs.factories.drain(..) {
            if self
                .exports
                .iter()
                .any(|(key, kind, _)| key == &local && *kind == ClientKind::Factory)
            {
                self.commonjs
                    .values
                    .push((name, ClientKind::Factory, false));
            }
        }
        std::mem::take(&mut self.commonjs.values)
    }
}
