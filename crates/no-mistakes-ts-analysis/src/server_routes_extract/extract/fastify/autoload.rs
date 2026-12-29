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
        if let Expression::CallExpression(factory) = plugin {
            if let Some(known) = self.loader_factory(factory) {
                let mut load = self.loader(call, parent);
                if !known {
                    load.options = None;
                }
                self.facts.autoloads.push(load);
                return true;
            }
        }
        let loader = match plugin {
            Expression::Identifier(id) => {
                !self.const_strings.shadows_module(id.name.as_str())
                    && self
                        .facts
                        .imports
                        .iter()
                        .any(|i| i.source == "@fastify/autoload" && i.local == id.name.as_str())
            }
            _ => {
                super::super::commonjs::server_module_from_require(plugin).as_deref()
                    == Some("@fastify/autoload")
            }
        };
        if !loader {
            return false;
        }
        self.facts.autoloads.push(self.loader(call, parent));
        true
    }

    pub(super) fn loader(&self, call: &CallExpression<'_>, parent: &str) -> Autoload {
        let obj = match call.arguments.get(1) {
            Some(Argument::ObjectExpression(obj)) => Some(obj.as_ref()),
            _ => None,
        };
        // Only a later explicit directory can supersede an opaque spread.
        let dir = obj
            .and_then(final_directory)
            .and_then(|expr| self.directory(expr));
        let options = obj.and_then(directory_options);
        let line = crate::text::line_number(self.source, call.span.start);
        Autoload {
            parent: parent.to_owned(),
            line,
            dir,
            options,
        }
    }

    fn directory(&self, expr: &Expression<'_>) -> Option<PathBuf> {
        let base = self.path.parent()?;
        if let Some(dir) = const_string(expr) {
            // A relative literal depends on the server process's working directory.
            let path = PathBuf::from(dir);
            return path.is_absolute().then(|| normalize_path(&path));
        }
        let Expression::CallExpression(call) = expr else {
            return None;
        };
        let is_path = |name: &str, method: &str| {
            !self.const_strings.shadows_module(name)
                && self.facts.imports.iter().any(|i| {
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
    // Custom discovery rules can remove a plugin altogether. Do not
    // present its local route as reachable without knowing the selection.
    for key in [
        "autoHooksPattern",
        "ignoreFilter",
        "matchFilter",
        "ignorePattern",
        "indexPattern",
        "scriptPattern",
        "maxDepth",
    ] {
        if option(obj, key).ok()?.is_some() {
            return None;
        }
    }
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
        outer: String::new(),
        encapsulate: boolean("encapsulate", true)?,
        append: boolean("appendAutoPrefix", false)?,
        directories: boolean("dirNameRoutePrefix", true)?,
        params: boolean("routeParams", false)?,
    })
}

fn final_directory<'a>(obj: &'a ObjectExpression<'a>) -> Option<&'a Expression<'a>> {
    for item in obj.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        if no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref() == Some("dir") {
            return Some(&prop.value);
        }
    }
    None
}
