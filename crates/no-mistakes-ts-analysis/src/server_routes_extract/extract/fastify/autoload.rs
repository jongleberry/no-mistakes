use super::{const_string, option, ServerRouteVisitor};
use crate::server_routes_extract::model::{Autoload, DirectoryOptions};
use crate::ts_resolver::normalize_path;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use std::path::PathBuf;

impl ServerRouteVisitor<'_> {
    pub(super) fn autoload(&mut self, call: &CallExpression<'_>, parent: &str) -> bool {
        let Some(plugin) = call.arguments.first().and_then(Argument::as_expression) else {
            return false;
        };
        let loader = match plugin {
            Expression::Identifier(id) => self
                .facts
                .imports
                .iter()
                .any(|i| i.source == "@fastify/autoload" && i.local == id.name.as_str()),
            _ => {
                super::super::commonjs::server_module_from_require(plugin).as_deref()
                    == Some("@fastify/autoload")
            }
        };
        if !loader {
            return false;
        }
        let obj = match call.arguments.get(1) {
            Some(Argument::ObjectExpression(obj)) => Some(obj.as_ref()),
            _ => None,
        };
        // Retain the directory even when a spread makes prefix options opaque.
        let dir = obj
            .and_then(|obj| {
                obj.properties.iter().rev().find_map(|item| {
                    let ObjectPropertyKind::ObjectProperty(prop) = item else {
                        return None;
                    };
                    (no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                        == Some("dir"))
                    .then_some(&prop.value)
                })
            })
            .and_then(|expr| self.directory(expr));
        let options = obj.and_then(directory_options);
        let line = crate::text::line_number(self.source, call.span.start);
        self.facts.autoloads.push(Autoload {
            parent: parent.to_owned(),
            line,
            dir,
            options,
        });
        true
    }

    fn directory(&self, expr: &Expression<'_>) -> Option<PathBuf> {
        let base = self.path.parent()?;
        if let Some(dir) = const_string(expr) {
            return Some(normalize_path(&base.join(dir)));
        }
        let Expression::CallExpression(call) = expr else {
            return None;
        };
        let is_path = |name: &str, method: &str| {
            self.facts.imports.iter().any(|i| {
                matches!(i.source.as_str(), "node:path" | "path")
                    && i.local == name
                    && (i.imported == method || (method == "default" && i.imported == "*"))
            })
        };
        match &call.callee {
            Expression::StaticMemberExpression(m)
                if matches!(m.property.name.as_str(), "join" | "resolve")
                    && matches!(&m.object, Expression::Identifier(id) if is_path(id.name.as_str(), "default")) =>
                {}
            Expression::Identifier(id)
                if is_path(id.name.as_str(), "join") || is_path(id.name.as_str(), "resolve") => {}
            _ => return None,
        }
        let (first, parts) = call.arguments.split_first()?;
        match first {
            Argument::Identifier(id) if id.name == "__dirname" => {}
            Argument::StaticMemberExpression(m)
                if m.property.name == "dirname"
                    && matches!(&m.object, Expression::ImportMeta(_)) => {}
            _ => return None,
        }
        let mut path = base.to_path_buf();
        for part in parts {
            let value = const_string(part.as_expression()?)?;
            let part = std::path::Path::new(&value);
            if part.is_absolute() {
                return None;
            }
            path.push(part);
        }
        Some(normalize_path(&path))
    }
}

fn directory_options(obj: &ObjectExpression<'_>) -> Option<DirectoryOptions> {
    let boolean = |key, default| match option(obj, key).ok()? {
        None => Some(default),
        Some(Expression::BooleanLiteral(b)) => Some(b.value),
        _ => None,
    };
    if boolean("autoHooks", false)? {
        return None;
    }
    let prefix = match option(obj, "options").ok()? {
        Some(Expression::ObjectExpression(options)) => match option(options, "prefix").ok()? {
            Some(value) => Some(const_string(value)?),
            None => None,
        },
        None => None,
        _ => return None,
    };
    Some(DirectoryOptions {
        prefix,
        directories: boolean("dirNameRoutePrefix", true)?,
        params: boolean("routeParams", false)?,
    })
}

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn plugin_option(
        &mut self,
        name: &str,
        expr: &Expression<'_>,
    ) {
        let prefix = match (name, expr) {
            ("prefixOverride" | "autoPrefix", _) => const_string(expr),
            ("autoConfig", Expression::ObjectExpression(obj)) => match option(obj, "prefix") {
                Ok(None) => return,
                Ok(Some(value)) => const_string(value),
                Err(()) => None,
            },
            ("autoConfig", _) => None,
            _ => return,
        };
        self.facts.plugin_prefixes.insert(name.to_owned(), prefix);
    }

    pub(in crate::server_routes_extract::extract) fn plugin_assignment(
        &mut self,
        expr: &oxc_ast::ast::AssignmentExpression<'_>,
    ) {
        if let oxc_ast::ast::AssignmentTarget::StaticMemberExpression(m) = &expr.left {
            if m.property.name == "exports"
                && matches!(&m.object, Expression::Identifier(id) if id.name == "module")
            {
                let params = match &expr.right {
                    Expression::FunctionExpression(f) => Some(&f.params),
                    Expression::ArrowFunctionExpression(f) => Some(&f.params),
                    _ => None,
                };
                self.facts.plugin_receiver = params
                    .and_then(|p| p.items.first())
                    .and_then(|p| super::binding_name(&p.pattern));
            }
            self.plugin_option(m.property.name.as_str(), &expr.right);
        }
    }
}
