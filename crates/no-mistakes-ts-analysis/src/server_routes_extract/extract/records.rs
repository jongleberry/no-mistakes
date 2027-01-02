mod chain;
mod express;
mod loops;
use super::{
    helpers::{method_name, mounted_binding, object_identifier},
    ServerRouteVisitor, VERBS,
};
use crate::server_routes_extract::model::{Binding, Framework, RouteSite};
use crate::text::line_number;
use oxc_ast::ast::{CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    pub(super) fn record_call(&mut self, call: &CallExpression<'_>) {
        if self.record_hono_chain(None, call) {
            return;
        }
        let Some(member) = call.callee.as_member_expression() else {
            return;
        };
        let Some(method) = no_mistakes_ts_facts::ast::member_property_name(member) else {
            return;
        };
        let object = member.object();
        if method == "use" || method == "route" {
            if method == "use" && self.direct_statements.contains(&call.span) {
                self.record_inline_require(call);
            }
            self.record_mount_or_api_route(call, object, method.as_ref());
        } else if method == "prefix" || method == "basePath" {
            self.record_prefix(call, object);
        } else if method == "on" {
            self.record_hono_on(call, object);
        } else if VERBS.contains(&method.as_ref()) {
            self.record_verb(call, object, method.as_ref());
        }
    }
    fn record_verb(&mut self, call: &CallExpression<'_>, object: &Expression<'_>, method: &str) {
        if self.client_http_from_expr(object) {
            return;
        }
        if self.record_chain(call, object, method) {
            return;
        }
        let Some(binding) = object_identifier(object).or_else(|| self.express_chain_owner(object))
        else {
            return;
        };
        let receiver = self.const_strings.receiver(&binding);
        let name = if receiver.starts_with("plugin@") {
            binding.as_str()
        } else {
            receiver
        };
        let registered = self.facts.bindings.get(name);
        let framework = registered.map_or(Framework::Heuristic, |b| b.framework);
        let prefixed = registered.is_some_and(|b| !b.prefixes.is_empty());
        if self.const_strings.is_non_router(&binding) {
            return;
        }
        if self.direct_iteration(call, &binding, method, framework) {
            return;
        }
        if framework == Framework::Express && self.express_routes(call, &binding, method) {
            return;
        }
        let mut paths = self.route_args(&call.arguments, framework == Framework::KoaRouter);
        if paths.is_empty() && call.arguments.len() >= 2 {
            if framework == Framework::Fastify {
                self.warn_route(
                    call.span.start,
                    crate::server_routes_extract::model::UNRESOLVED_ROUTE,
                );
                return;
            }
            if framework == Framework::Heuristic {
                let receiver = self.const_strings.receiver(&binding).to_owned();
                self.pending_route(call, &receiver, None);
            }
        }
        // A saved app.route(path) takes a handler alone. Its path comes
        // from the binding, whereas a lookup or deletion supplies the key directly.
        if matches!(method, "get" | "delete")
            && !paths.is_empty()
            && matches!(framework, Framework::Express | Framework::Heuristic)
            && super::literals::is_lookup_or_delete_call(framework, &call.arguments)
        {
            return;
        }
        if paths.is_empty() && prefixed {
            paths.push("/".to_string());
        }
        if framework == Framework::Express && paths.is_empty() && call.arguments.len() >= 2 {
            self.record_express_paths(
                call,
                &binding,
                method,
                self.express_paths(call.arguments.first()),
            );
            return;
        }
        for path in paths {
            self.push_route(call, &binding, method, &path);
        }
    }
    fn record_hono_on(&mut self, call: &CallExpression<'_>, object: &Expression<'_>) {
        let (Some(binding), [methods, paths, ..]) =
            (object_identifier(object), call.arguments.as_slice())
        else {
            return;
        };
        let paths = self.literal_args(paths);
        for method in self.literal_args(methods) {
            for path in &paths {
                self.push_route(call, &binding, &method_name(&method), path);
            }
        }
    }
    fn record_mount_or_api_route(
        &mut self,
        call: &CallExpression<'_>,
        object: &Expression<'_>,
        method: &str,
    ) {
        let Some(parent) = object_identifier(object) else {
            return;
        };
        if method == "use" && self.framework_for(&parent) == Framework::Express {
            self.express_mount(call, &parent);
            return;
        }
        let (prefix, child_args) =
            match call.arguments.first().and_then(|arg| self.literal_arg(arg)) {
                Some(prefix) => (prefix, &call.arguments[1..]),
                None if method == "use" => ("/".to_string(), call.arguments.as_slice()),
                None => return,
            };
        for child in child_args.iter().filter_map(mounted_binding) {
            let line = (method == "route").then(|| line_number(self.source, call.span.start));
            self.facts.record_mount(&parent, child, &prefix, line);
        }
    }
    fn record_prefix(&mut self, call: &CallExpression<'_>, object: &Expression<'_>) {
        let Some(binding) = object_identifier(object) else {
            return;
        };
        let Some(prefix) = call.arguments.first().and_then(|arg| self.literal_arg(arg)) else {
            return;
        };
        self.facts
            .bindings
            .entry(binding)
            .or_insert_with(|| Binding::new(Framework::Heuristic, None))
            .prefixes
            .push(prefix);
    }
    pub(super) fn push_route(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
        path: &str,
    ) {
        let receiver = self.const_strings.receiver(binding);
        let site = self.route_site(call, receiver, method, path);
        // Only the graph can confirm a registration from another module.
        // Keep Hono's binding index aligned with mounts and prefixes meanwhile.
        if receiver.starts_with("plugin@") && receiver != binding {
            self.facts
                .route_parameters
                .entry(receiver.to_owned())
                .or_insert_with(|| binding.to_owned());
        }
        self.facts.route_bindings.insert(binding.to_owned());
        self.facts.routes.push(site);
    }
    pub(super) fn route_site(
        &self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
        path: &str,
    ) -> RouteSite {
        let framework = self.framework_for(binding);
        let query_params = self.query_params_from_call(call, &self.named_handler_query_params);
        RouteSite {
            file: self.path.to_path_buf(),
            line: line_number(self.source, self.hono.registration_start(call)),
            binding: binding.to_string(),
            method: method_name(method),
            raw_path: path.to_string(),
            path: path.to_string(),
            query_params,
            framework,
            implicit_head: framework == Framework::Heuristic && method_name(method) == "get",
        }
    }
}
