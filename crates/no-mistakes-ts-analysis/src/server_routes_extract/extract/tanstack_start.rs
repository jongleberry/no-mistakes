use super::{helpers::const_string, ServerRouteVisitor};
use crate::server_routes_extract::model::{Binding, Framework, RouteSite};
use crate::text::line_number;
use no_mistakes_ts_facts::ast::member_property_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::GetSpan;
use std::collections::HashMap;

impl ServerRouteVisitor<'_> {
    pub(super) fn collect_tanstack_start_routes(&mut self, program: &Program<'_>) {
        let imports = TanstackImports::from_visitor(self);
        if imports.is_empty() {
            return;
        }
        let consts = collect_top_level_consts(program);
        let mut found = false;
        for expr in top_level_exprs(program) {
            found |= self.check_tanstack_expr(expr, &imports, &consts);
        }
        if found {
            self.facts
                .bindings
                .entry(TANSTACK_BINDING.to_string())
                .or_insert_with(|| Binding::new(Framework::TanstackStart, None));
        }
    }

    fn check_tanstack_expr<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        imports: &TanstackImports,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
    ) -> bool {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
            return false;
        };
        if let Expression::CallExpression(inner) = unwrap_ts_wrappers(&call.callee) {
            if let Some(path_expr) = imports.factory_arg(inner, false) {
                return self.record_file_route(call, path_expr, consts);
            }
        }
        if let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() {
            if member_property_name(member).as_deref() == Some("methods") {
                if let Some(path_expr) = imports.server_route_arg(member.object()) {
                    if let Some(handlers) = call.arguments.first().and_then(|a| a.as_expression()) {
                        return self.record_handlers(call, path_expr, handlers, consts);
                    }
                }
            }
        }
        false
    }

    fn record_file_route<'a>(
        &mut self,
        call: &'a CallExpression<'a>,
        path_expr: &'a Expression<'a>,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
    ) -> bool {
        let Some(raw_opts) = call.arguments.first().and_then(|a| a.as_expression()) else {
            return false;
        };
        let Expression::ObjectExpression(opts_obj) = resolve_const(raw_opts, consts) else {
            self.warn(
                raw_opts.span().start,
                "Unanalyzable TanStack Start route options. Use an object literal so server handlers can be indexed.",
            );
            return false;
        };
        let (server_expr, opt_warnings) = inspect_route_options(opts_obj, consts, 0);
        self.warn_all(&opt_warnings, "Unanalyzable TanStack Start route options. Use literal properties or a same-file const spread so server handlers can be indexed.");
        let Some(server_expr) = server_expr.filter(|e| !is_nullish(resolve_const(e, consts)))
        else {
            return false;
        };
        let Expression::ObjectExpression(server_obj) = resolve_const(server_expr, consts) else {
            self.warn(server_expr.span().start, "Unanalyzable TanStack Start server route options. Use an object literal so server handlers can be indexed.");
            return false;
        };
        let (handlers, warn_offsets) = inspect_server_object(server_obj, consts, 0);
        self.warn_all(&warn_offsets, "Unanalyzable TanStack Start server route options. Use literal properties or a same-file const spread so server handlers can be indexed.");
        handlers
            .filter(|expr| !is_nullish(resolve_const(expr, consts)))
            .is_some_and(|expr| self.record_handlers(call, path_expr, expr, consts))
    }

    fn record_handlers<'a>(
        &mut self,
        call: &'a CallExpression<'a>,
        path_expr: &'a Expression<'a>,
        handlers_expr: &'a Expression<'a>,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
    ) -> bool {
        let Some(raw_path) = const_string(resolve_const(path_expr, consts)) else {
            self.warn(
                call.span.start,
                "Unanalyzable TanStack Start server route path. Use a string literal or a const string so the route can be indexed.",
            );
            return false;
        };
        let Some(obj) = unwrap_handlers_object(handlers_expr, consts) else {
            self.warn(
                handlers_expr.span().start,
                "Unanalyzable TanStack Start server route handlers. Use an object literal or createHandlers({...}) so methods can be indexed.",
            );
            return false;
        };
        let normalized = normalize_tanstack_path(&raw_path);
        let mut sites: Vec<RouteSite> = Vec::new();
        self.record_handler_props(obj, &normalized, consts, 0, &mut sites);
        let found = !sites.is_empty();
        self.facts.routes.extend(sites);
        found
    }

    fn record_handler_props<'a>(
        &mut self,
        obj: &'a ObjectExpression<'a>,
        normalized: &NormalizedTanstackPath,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
        depth: usize,
        sites: &mut Vec<RouteSite>,
    ) {
        if depth >= MAX_CONST_DEPTH {
            return;
        }
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::SpreadProperty(spread) => match unwrap_create_handlers_or_object(&spread.argument, consts) {
                    Some(inner) => self.record_handler_props(inner, normalized, consts, depth + 1, sites),
                    None => self.warn(spread.span.start, "Unanalyzable TanStack Start server route handlers spread. Use a same-file const object so methods can be indexed."),
                },
                ObjectPropertyKind::ObjectProperty(entry) => {
                    let qp = self.query_params_from_handler(&entry.value);
                    self.put_handler(&entry.key, entry.span.start, normalized, qp, consts, sites);
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    self.put_handler(&method.key, method.span.start, normalized, Vec::new(), consts, sites);
                }
            }
        }
    }

    fn put_handler(
        &mut self,
        key: &oxc_ast::ast::PropertyKey<'_>,
        offset: u32,
        normalized: &NormalizedTanstackPath,
        query_params: Vec<String>,
        consts: &HashMap<&str, &Expression<'_>>,
        sites: &mut Vec<RouteSite>,
    ) {
        if let Some(warn_at) = put_tanstack_handler(
            self.path,
            self.source,
            key,
            offset,
            normalized,
            query_params,
            consts,
            sites,
        ) {
            self.warn(warn_at, "Unanalyzable TanStack Start server route handler key. Use a literal HTTP method or a const string so the route can be indexed.");
        }
    }

    fn warn(&mut self, offset: u32, message: &str) {
        self.facts
            .diagnostics
            .push((line_number(self.source, offset), message.to_owned()));
    }

    fn warn_all(&mut self, offsets: &[u32], message: &str) {
        for &offset in offsets {
            self.warn(offset, message);
        }
    }
}

mod imports;
mod path;
mod support;
#[cfg(test)]
mod tests;
use imports::{put_tanstack_handler, top_level_exprs, TanstackImports, TANSTACK_BINDING};
use path::{normalize_tanstack_path, NormalizedTanstackPath};
use support::{
    collect_top_level_consts, inspect_route_options, inspect_server_object, is_nullish,
    resolve_const, unwrap_create_handlers_or_object, unwrap_handlers_object, MAX_CONST_DEPTH,
};
