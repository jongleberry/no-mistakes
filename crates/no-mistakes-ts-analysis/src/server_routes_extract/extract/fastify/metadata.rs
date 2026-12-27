use super::{const_string, option, ServerRouteVisitor};
use crate::server_routes_extract::model::PluginScope;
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
        let target = match owner {
            Some(name) => self
                .facts
                .plugin_assignments
                .entry(name.to_owned())
                .or_default(),
            None => &mut self.facts.plugin_prefixes,
        };
        target.insert(name.to_owned(), prefix);
    }

    pub(in crate::server_routes_extract::extract) fn plugin_assignment(
        &mut self,
        expr: &oxc_ast::ast::AssignmentExpression<'_>,
    ) {
        if let oxc_ast::ast::AssignmentTarget::ComputedMemberExpression(m) = &expr.left {
            if let (Expression::Identifier(id), Some(key)) =
                (&m.object, const_string(&m.expression))
            {
                self.plugin_option(
                    (id.name != "exports").then_some(id.name.as_str()),
                    &key,
                    &expr.right,
                );
            }
        }
        if let oxc_ast::ast::AssignmentTarget::StaticMemberExpression(m) = &expr.left {
            if m.property.name == "exports"
                && matches!(&m.object, Expression::Identifier(id) if id.name == "module")
            {
                if let Expression::Identifier(id) = &expr.right {
                    self.facts.plugin_name = Some(id.name.to_string());
                }
                let params = match &expr.right {
                    Expression::FunctionExpression(f) => Some(&f.params),
                    Expression::ArrowFunctionExpression(f) => Some(&f.params),
                    _ => None,
                };
                self.facts.plugin_receiver = params
                    .and_then(|p| p.items.first())
                    .and_then(|p| super::binding_name(&p.pattern));
                self.plugin_wrapper(&expr.right);
            }
            let owner = match &m.object {
                Expression::Identifier(id) if id.name == "exports" => None,
                Expression::Identifier(id) => Some(id.name.as_str()),
                Expression::StaticMemberExpression(member)
                    if member.property.name == "exports"
                        && matches!(&member.object, Expression::Identifier(id) if id.name == "module") =>
                {
                    None
                }
                _ => return,
            };
            self.plugin_option(owner, m.property.name.as_str(), &expr.right);
        }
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
        if self.facts.exports.contains_key("autoload") {
            self.facts.plugin_enabled.entry(None).or_insert(None);
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn plugin_wrapper(
        &mut self,
        expr: &Expression<'_>,
    ) {
        let Expression::CallExpression(call) = expr else {
            return;
        };
        let wrapper = match &call.callee {
            Expression::Identifier(id) => self
                .facts
                .imports
                .iter()
                .any(|i| i.source == "fastify-plugin" && i.local == id.name.as_str()),
            callee => {
                super::super::commonjs::server_module_from_require(callee).as_deref()
                    == Some("fastify-plugin")
            }
        };
        if !wrapper {
            return;
        }
        self.facts.plugin_scope = match call.arguments.get(1) {
            None | Some(Argument::StringLiteral(_)) => PluginScope::Parent,
            Some(Argument::ObjectExpression(obj)) => match option(obj, "encapsulate") {
                Ok(Some(Expression::BooleanLiteral(b))) if b.value => PluginScope::Encapsulated,
                Ok(None | Some(Expression::BooleanLiteral(_))) => PluginScope::Parent,
                _ => PluginScope::Unknown,
            },
            _ => PluginScope::Unknown,
        };
        let params = match call.arguments.first() {
            Some(Argument::ArrowFunctionExpression(f)) => Some(&f.params),
            Some(Argument::FunctionExpression(f)) => Some(&f.params),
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
        self.facts.plugin_receiver = params
            .and_then(|p| p.items.first())
            .and_then(|p| super::binding_name(&p.pattern));
    }
}
