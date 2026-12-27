mod autoload;
mod callbacks;
mod metadata;
use super::{
    const_string,
    helpers::{binding_name, binding_names, object_identifier},
    ServerRouteVisitor, VERBS,
};
use crate::server_routes_extract::{
    model::{Binding, Framework},
    normalize::join_paths_for_matching,
};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::walk;

pub(super) fn option<'a>(
    obj: &'a ObjectExpression<'a>,
    key: &str,
) -> Result<Option<&'a Expression<'a>>, ()> {
    let mut value = None;
    for item in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return Err(());
        };
        if prop.key.is_computed() {
            return Err(());
        }
        if no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref() == Some(key) {
            value = Some(&prop.value);
        }
    }
    Ok(value)
}

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn record_export_variables(&mut self, export: &oxc_ast::ast::ExportDeclaration<'_>) {
        if let oxc_ast::ast::Declaration::FunctionDeclaration(f) = &export.declaration {
            if let Some(id) = &f.id {
                self.facts
                    .exports
                    .insert(id.name.to_string(), id.name.to_string());
            }
        }
        if let oxc_ast::ast::Declaration::VariableDeclaration(var_decl) = &export.declaration {
            for decl in &var_decl.declarations {
                for name in binding_names(&decl.id) {
                    if let (Some(_), Some(value)) = (binding_name(&decl.id), &decl.init) {
                        self.plugin_option(None, &name, value);
                    }
                    self.facts.exports.insert(name.clone(), name);
                }
            }
        }
    }

    pub(super) fn warn_route(&mut self, start: u32, message: &str) {
        self.facts.diagnostics.push((
            crate::text::line_number(self.source, start),
            message.to_owned(),
        ));
    }

    pub(super) fn fastify_call(&mut self, call: &CallExpression<'a>) -> bool {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return false;
        };
        let Some(parent) = object_identifier(&member.object) else {
            return false;
        };
        let parent = self.const_strings.receiver(&parent).to_owned();
        if member.property.name == "register" && self.autoload(call, &parent) {
            return true;
        }
        let binding = self.facts.bindings.get(&parent);
        if binding.is_none() && member.property.name == "route" {
            self.pending_object_route(call, &parent);
            return false;
        }
        let callback = self.const_strings.is_receiver(&parent)
            && member.property.name == "register"
            && matches!(
                call.arguments.first(),
                Some(Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_))
            );
        if !binding.map_or(callback, |b| b.framework == Framework::Fastify) {
            return false;
        }
        match member.property.name.as_str() {
            "route" => {
                if let Some((method, url)) = route_options(call) {
                    self.push_route(call, &parent, &method, &url);
                } else {
                    self.warn_route(
                        call.span.start,
                        crate::server_routes_extract::model::UNRESOLVED_ROUTE,
                    );
                }
                false
            }
            "register" => {
                let param = match call.arguments.first() {
                    Some(Argument::ArrowFunctionExpression(f)) => f.params.items.first(),
                    Some(Argument::FunctionExpression(f)) => f.params.items.first(),
                    _ => None,
                };
                let Some(name) = param.and_then(|p| binding_name(&p.pattern)) else {
                    if binding.is_some() {
                        self.warn_route(call.span.start, "Cannot resolve Fastify plugin receiver");
                    }
                    return false;
                };
                let path = plugin_prefix(call).map(|prefix| {
                    join_paths_for_matching(
                        binding
                            .and_then(|b| b.prefixes.first())
                            .map_or("", String::as_str),
                        &prefix,
                    )
                });
                if binding.is_none() {
                    self.pending_callback(call, parent, name, path);
                    return true;
                }
                self.bound_callback(call, parent, name, path);
                true
            }
            _ => false,
        }
    }

    fn bound_callback(
        &mut self,
        call: &CallExpression<'a>,
        parent: String,
        name: String,
        path: Option<String>,
    ) {
        let old = self
            .facts
            .bindings
            .insert(name.clone(), Binding::new(Framework::Fastify, None));
        let start = self.facts.routes.len();
        let first_load = self.facts.autoloads.len();
        walk::walk_call_expression(self, call);
        for load in &mut self.facts.autoloads[first_load..] {
            load.mount_under(&name, &parent, path.as_deref());
        }
        self.facts.bindings.remove(&name);
        if let Some(old) = old {
            self.facts.bindings.insert(name.clone(), old);
        }
        let Some(path) = path else {
            self.facts.routes.truncate(start);
            self.warn_route(call.span.start, "Cannot resolve Fastify register prefix");
            return;
        };
        for site in &mut self.facts.routes[start..] {
            if site.binding == name {
                site.raw_path = join_paths_for_matching(&path, &site.raw_path);
                site.path.clone_from(&site.raw_path);
                site.binding.clone_from(&parent);
            }
        }
    }
}

fn plugin_prefix(call: &CallExpression<'_>) -> Option<String> {
    match call.arguments.get(1) {
        None => Some(String::new()),
        Some(Argument::ObjectExpression(obj)) => match option(obj, "prefix").ok()? {
            Some(expr) => const_string(expr),
            None => Some(String::new()),
        },
        _ => None,
    }
}

fn route_options(call: &CallExpression<'_>) -> Option<(String, String)> {
    let Argument::ObjectExpression(obj) = call.arguments.first()? else {
        return None;
    };
    let method = const_string(option(obj, "method").ok()??)?.to_ascii_lowercase();
    let url = const_string(option(obj, "url").ok()??)?;
    VERBS.contains(&method.as_str()).then_some((method, url))
}
