use super::{const_string, option, ServerRouteVisitor};
use oxc_ast::ast::Expression;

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
        // Only modules exporting autoload metadata need local binding resolution.
        let keys = ["autoload", "autoPrefix", "prefixOverride", "autoConfig"];
        if !keys.iter().any(|key| self.facts.exports.contains_key(*key)) {
            return;
        }
        for statement in &program.body {
            let oxc_ast::ast::Statement::VariableDeclaration(vars) = statement else {
                continue;
            };
            for decl in &vars.declarations {
                let (Some(local), Some(value)) = (super::binding_name(&decl.id), &decl.init) else {
                    continue;
                };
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
