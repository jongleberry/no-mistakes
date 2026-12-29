use super::{const_string, option, runtime::ExportsBinding, ServerRouteVisitor};
use oxc_ast::ast::{Argument, Expression};

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn plugin_option(
        &mut self,
        owner: Option<&str>,
        name: &str,
        expr: &Expression<'_>,
    ) {
        if name == "autoload" {
            let enabled = match expr {
                Expression::BooleanLiteral(value) => Some(value.value),
                _ => None,
            };
            self.facts
                .plugin_enabled
                .insert(owner.map(str::to_owned), enabled);
            return;
        }
        let prefix = match (name, expr) {
            ("prefixOverride" | "autoPrefix", _) => const_string(expr),
            ("autoConfig", Expression::ObjectExpression(obj)) => match option(obj, "prefix") {
                Ok(None) => Some(String::new()),
                Ok(Some(value)) => const_string(value),
                Err(()) => None,
            },
            ("autoConfig", _) => None,
            _ => return,
        };
        self.set_plugin_prefix(owner, name, prefix);
    }

    pub(in crate::server_routes_extract::extract) fn plugin_assignment(
        &mut self,
        expr: &oxc_ast::ast::AssignmentExpression<'_>,
    ) {
        use oxc_ast::ast::AssignmentTarget;
        let (object, key) = match &expr.left {
            AssignmentTarget::ComputedMemberExpression(m) => {
                let Some(key) = const_string(&m.expression) else {
                    return self.metadata_write(&m.object, None, expr);
                };
                (&m.object, std::borrow::Cow::Owned(key))
            }
            AssignmentTarget::StaticMemberExpression(m) => (
                &m.object,
                std::borrow::Cow::Borrowed(m.property.name.as_str()),
            ),
            _ => return,
        };
        if key == "exports" && matches!(object, Expression::Identifier(id) if id.name == "module") {
            self.replace_plugin();
            let value = expr.right.get_inner_expression();
            let rebound = matches!(value, Expression::AssignmentExpression(inner)
                if inner.operator.is_assign() && inner.left.get_identifier_name() == Some("exports"));
            self.runtime.exports_binding = if rebound || value.is_specific_id("exports") {
                ExportsBinding::Attached
            } else {
                ExportsBinding::Detached
            };
            let value = match value {
                Expression::AssignmentExpression(inner) if rebound => {
                    inner.right.get_inner_expression()
                }
                _ => value,
            };
            if let Expression::Identifier(id) = value {
                self.facts.plugin_name = Some(id.name.to_string());
            }
            let params = match value {
                Expression::FunctionExpression(f) => Some(f.params.as_ref()),
                Expression::ArrowFunctionExpression(f) => Some(f.params.as_ref()),
                _ => None,
            };
            self.facts.plugin_receiver = params.and_then(super::receiver);
            self.plugin_wrapper(value);
        }
        if (self.runtime.exports_binding == ExportsBinding::Attached
            && matches!(object, Expression::Identifier(id) if id.name == "exports"))
            || object.is_specific_member_access("module", "exports")
        {
            self.commonjs_function(&key, &expr.right);
        }
        self.metadata_write(object, Some(&key), expr);
    }
}

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn resolve_plugin_exports(
        &mut self,
        program: &oxc_ast::ast::Program<'_>,
    ) {
        let keys = ["autoload", "autoPrefix", "prefixOverride", "autoConfig"];
        use oxc_ast::ast::{Declaration, Statement};
        for key in keys {
            if self.facts.reexports.contains_key(key) {
                if key == "autoload" {
                    self.facts.plugin_enabled.insert(None, None);
                } else {
                    self.facts.plugin_prefixes.insert(key.into(), None);
                }
            }
        }
        for statement in &program.body {
            let vars = match statement {
                Statement::VariableDeclaration(vars) => vars,
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::VariableDeclaration(vars) => vars,
                    _ => continue,
                },
                _ => continue,
            };
            for decl in &vars.declarations {
                let (Some(local), Some(value)) = (super::binding_name(&decl.id), &decl.init) else {
                    continue;
                };
                if self.facts.plugin_name.as_ref() == Some(&local)
                    || (!self.facts.exports.contains_key("default")
                        && self.facts.plugin_name.is_none()
                        && self.facts.exports.contains_key(&local))
                {
                    self.plugin_wrapper(value);
                }
                for key in keys {
                    if self.facts.exports.get(key) == Some(&local) {
                        self.plugin_option(None, key, value);
                    }
                }
            }
        }
        if self.runtime.multiple_exports {
            self.facts.plugin_enabled.insert(None, None);
        }
        if self.facts.exports.contains_key("autoload") {
            self.facts.plugin_enabled.entry(None).or_insert(None);
        }
    }
}

impl ServerRouteVisitor<'_> {
    // Local barrels need the project resolver. Keep the candidate and its
    // options together until the graph can confirm the wrapper's identity.
    pub(super) fn wrapper_candidate(&mut self, name: &str, callee: &Expression<'_>) -> bool {
        let Some((source, imported)) = self.plugin_source(callee) else {
            return false;
        };
        if source == "fastify-plugin" {
            return true;
        }
        self.facts
            .plugin_wrappers
            .insert(name.into(), (source, imported));
        true
    }

    pub(in crate::server_routes_extract::extract) fn plugin_wrapper(
        &mut self,
        expr: &Expression<'_>,
    ) {
        let Expression::CallExpression(call) = expr else {
            return;
        };
        if !self.wrapper_candidate("default", &call.callee) {
            self.facts.plugin_scope = crate::server_routes_extract::model::PluginScope::Unknown;
            return;
        }
        self.facts.plugin_scope = super::functions::scope(call);
        let params = match call.arguments.first() {
            Some(Argument::ArrowFunctionExpression(f)) => Some(f.params.as_ref()),
            Some(Argument::FunctionExpression(f)) => Some(f.params.as_ref()),
            Some(Argument::Identifier(id)) => {
                // fastify-plugin returns the same function. Keep properties set
                // through the exported alias when resolving its inner handler.
                let inner = id.name.to_string();
                if let Some(alias) = self.facts.plugin_name.replace(inner.clone()) {
                    let facts = &mut self.facts;
                    if let Some(props) = facts.plugin_assignments.remove(&alias) {
                        facts
                            .plugin_assignments
                            .entry(inner.clone())
                            .or_default()
                            .extend(props);
                    }
                    if let Some(enabled) = facts.plugin_enabled.remove(&Some(alias)) {
                        facts.plugin_enabled.insert(Some(inner), enabled);
                    }
                }
                None
            }
            _ => None,
        };
        self.facts.plugin_receiver = params.and_then(|p| {
            self.plugin_params
                .get(&p.span.start)
                .cloned()
                .or_else(|| super::receiver(p))
        });
    }
}
