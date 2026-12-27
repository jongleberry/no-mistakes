use super::{join_paths_for_matching, plugin_prefix, route_options, ServerRouteVisitor};
use crate::server_routes_extract::model::{
    Binding, Framework, PluginMount, RegisterCallback, RouteSite, UNRESOLVED_RECEIVER,
    UNRESOLVED_REGISTER,
};
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::walk;

impl<'a> ServerRouteVisitor<'a> {
    // A first parameter alone does not establish Fastify ownership. Save ordinary
    // verbs separately from Fastify-only object routes until autoload resolution.
    pub(super) fn pending_callback(
        &mut self,
        call: &CallExpression<'a>,
        parent: String,
        child: String,
        prefix: Option<String>,
    ) {
        let start = self.facts.routes.len();
        let first_plugin = self.facts.plugin_mounts.len();
        let outer = self.pending_register.replace(Box::new(RegisterCallback {
            parent,
            child,
            prefix,
            line: line_number(self.source, call.span.start),
            routes: Vec::new(),
            object_routes: Vec::new(),
            diagnostics: Vec::new(),
            nested: Vec::new(),
            loads: self.facts.autoloads.len()..0,
        }));
        walk::walk_call_expression(self, call);
        let mut callback = std::mem::replace(&mut self.pending_register, outer)
            .expect("register callback restored after walking nested calls");
        self.mount_plugins(
            first_plugin,
            &callback.child,
            &callback.parent,
            callback.prefix.as_deref(),
        );
        callback.loads.end = self.facts.autoloads.len();
        callback.routes = self
            .facts
            .routes
            .extract_if(start.., |site| site.binding == callback.child)
            .collect();
        if let Some(outer) = &mut self.pending_register {
            outer.nested.push(*callback);
        } else {
            self.facts.register_callbacks.push(*callback);
        }
    }

    pub(super) fn pending_object_route(&mut self, call: &CallExpression<'_>, parent: &str) {
        let route =
            route_options(call).map(|(method, url)| self.route_site(call, parent, &method, &url));
        self.pending_route(call, parent, route);
    }

    pub(in crate::server_routes_extract::extract) fn pending_route(
        &mut self,
        call: &CallExpression<'_>,
        parent: &str,
        route: Option<RouteSite>,
    ) {
        let line = line_number(self.source, call.span.start);
        if let Some(callback) = self.pending_register.as_mut().filter(|c| c.child == parent) {
            if let Some(site) = route {
                callback.object_routes.push(site);
            } else {
                callback.diagnostics.push((
                    line,
                    crate::server_routes_extract::model::UNRESOLVED_ROUTE.into(),
                ));
            }
        } else if self.const_strings.is_receiver(parent) {
            self.facts
                .plugin_routes
                .push((parent.to_owned(), line, route));
        }
    }

    fn plugin_source(&self, expr: &Expression<'_>) -> Option<String> {
        match expr {
            Expression::Identifier(id) => self
                .facts
                .imports
                .iter()
                .find(|i| i.local == id.name.as_str())
                .map(|i| i.source.clone())
                .or_else(|| self.commonjs_plugins.get(id.name.as_str()).cloned()),
            Expression::ImportExpression(import) => super::const_string(&import.source),
            Expression::StaticMemberExpression(member) => self.plugin_source(&member.object),
            Expression::CallExpression(call) if self.is_plugin_wrapper(&call.callee) => {
                self.plugin_source(call.arguments.first()?.as_expression()?)
            }
            _ => super::super::commonjs::server_module_from_require(expr).map(|s| s.into_owned()),
        }
    }

    pub(super) fn register_plugin(
        &mut self,
        call: &CallExpression<'_>,
        parent: String,
        bound: bool,
    ) {
        let source = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(|expr| self.plugin_source(expr));
        if let Some(source) = source {
            self.facts.plugin_mounts.push(PluginMount {
                bound,
                source,
                parent,
                prefix: plugin_prefix(call),
                outer: Some(String::new()),
                line: line_number(self.source, call.span.start),
            });
        } else if bound {
            self.warn_route(call.span.start, UNRESOLVED_RECEIVER);
        }
    }

    pub(super) fn bound_callback(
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
        let first_plugin = self.facts.plugin_mounts.len();
        let first_load = self.facts.autoloads.len();
        walk::walk_call_expression(self, call);
        for load in &mut self.facts.autoloads[first_load..] {
            load.mount_under(&name, &parent, path.as_deref());
        }
        self.mount_plugins(first_plugin, &name, &parent, path.as_deref());
        self.facts.bindings.remove(&name);
        if let Some(old) = old {
            self.facts.bindings.insert(name.clone(), old);
        }
        let Some(path) = path else {
            self.facts
                .routes
                .extract_if(start.., |site| site.binding == name)
                .for_each(drop);
            self.warn_route(call.span.start, UNRESOLVED_REGISTER);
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

    fn mount_plugins(&mut self, first_plugin: usize, name: &str, parent: &str, path: Option<&str>) {
        for plugin in &mut self.facts.plugin_mounts[first_plugin..] {
            if plugin.parent == name {
                plugin.parent = parent.to_owned();
                plugin.outer = path
                    .zip(plugin.outer.as_ref())
                    .map(|(path, outer)| join_paths_for_matching(path, outer));
            }
        }
    }
}
