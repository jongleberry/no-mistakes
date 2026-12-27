use super::{route_options, ServerRouteVisitor};
use crate::server_routes_extract::model::RegisterCallback;
use crate::text::line_number;
use oxc_ast::ast::CallExpression;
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
        if self
            .pending_register
            .as_ref()
            .is_none_or(|c| c.child != parent)
        {
            return;
        }
        let route =
            route_options(call).map(|(method, url)| self.route_site(call, parent, &method, &url));
        if let Some(callback) = &mut self.pending_register {
            if let Some(site) = route {
                callback.object_routes.push(site);
            } else {
                callback.diagnostics.push((
                    line_number(self.source, call.span.start),
                    crate::server_routes_extract::model::UNRESOLVED_ROUTE.into(),
                ));
            }
        }
    }
}
