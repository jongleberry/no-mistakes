use super::{object_identifier, Argument, Expression, ServerRouteVisitor};
use crate::server_routes_extract::extract::commonjs::mounts::mount_elements;

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn record_awaited_imports(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclarator<'_>,
    ) {
        crate::awaited_imports::visit_declarator(decl, |source, imported, local| {
            // The module index is file-wide. Keep the synthetic key in the
            // lexical scope so sibling functions can reuse a local name.
            let key = format!("#await:{}", local.span.start);
            self.hono.value_imports.insert(key.clone());
            self.const_strings
                .bind_awaited_import(local.name.as_str(), key.clone());
            self.facts
                .imports
                .push(crate::server_routes_extract::model::ImportBinding {
                    local: key,
                    imported: imported.to_owned(),
                    source: source.to_owned(),
                });
        });
    }

    pub(super) fn express_children(
        &mut self,
        arg: &Argument<'_>,
        position: usize,
        start: u32,
    ) -> Vec<(String, bool)> {
        let Argument::ArrayExpression(array) = arg else {
            return arg
                .as_expression()
                .and_then(|expr| self.express_child(expr))
                .into_iter()
                .collect();
        };
        let mut children = Vec::new();
        for item in mount_elements(array) {
            if let Some(child) = item.and_then(|expr| self.express_child(expr)) {
                if !child.1
                    && position > 0
                    && self.const_strings.is_unbound(&child.0)
                    && !self.hono.value_imports.contains(&child.0)
                    && !self.facts.bindings.contains_key(&child.0)
                {
                    self.warn_route(start, "Cannot resolve Express child router");
                }
                children.push(child);
            } else if matches!(
                item,
                None | Some(
                    Expression::ConditionalExpression(_) | Expression::LogicalExpression(_)
                )
            ) || (position > 0 && item.is_some_and(Expression::is_member_expression))
            {
                self.warn_route(start, "Cannot resolve Express child router");
            }
        }
        children
    }

    fn express_child(&self, expr: &Expression<'_>) -> Option<(String, bool)> {
        if let Expression::CallExpression(call) = expr.get_inner_expression() {
            let Expression::Identifier(id) = &call.callee else {
                return None;
            };
            return (id.name != "require")
                .then(|| (self.const_strings.factory_key(id.name.as_str()), true));
        }
        let name = object_identifier(expr)?;
        if self.const_strings.is_handler(&name) || self.const_strings.module_source(&name).is_some()
        {
            return None;
        }
        Some(match self.const_strings.saved_call(&name) {
            Some(callee) => (callee.to_owned(), true),
            None => (
                self.const_strings
                    .import_key(&name)
                    .map(str::to_owned)
                    .unwrap_or(name),
                false,
            ),
        })
    }
}
