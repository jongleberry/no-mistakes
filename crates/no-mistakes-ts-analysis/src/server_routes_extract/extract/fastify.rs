mod autoload;
use super::{
    const_string,
    helpers::{binding_name, object_identifier},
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
        if member.property.name == "register" && self.autoload(call, &parent) {
            return true;
        }
        let Some(binding) = self
            .facts
            .bindings
            .get(&parent)
            .filter(|b| b.framework == Framework::Fastify)
        else {
            return false;
        };
        match member.property.name.as_str() {
            "route" => {
                if let Some((method, url)) = route_options(call) {
                    self.push_route(call, &parent, &method, &url);
                } else {
                    self.warn_route(
                        call.span.start,
                        "Cannot resolve Fastify route method or URL",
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
                    self.warn_route(call.span.start, "Cannot resolve Fastify plugin receiver");
                    return false;
                };
                let Some(prefix) = plugin_prefix(call) else {
                    self.warn_route(call.span.start, "Cannot resolve Fastify register prefix");
                    return true;
                };
                let path = join_paths_for_matching(
                    binding.prefixes.first().map_or("", String::as_str),
                    &prefix,
                );
                let old = self
                    .facts
                    .bindings
                    .insert(name.clone(), Binding::new(Framework::Fastify, None));
                let start = self.facts.routes.len();
                walk::walk_call_expression(self, call);
                for site in &mut self.facts.routes[start..] {
                    if site.binding == name {
                        site.raw_path = join_paths_for_matching(&path, &site.raw_path);
                        site.path.clone_from(&site.raw_path);
                        site.binding.clone_from(&parent);
                    }
                }
                self.facts.bindings.remove(&name);
                if let Some(old) = old {
                    self.facts.bindings.insert(name, old);
                }
                true
            }
            _ => false,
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
