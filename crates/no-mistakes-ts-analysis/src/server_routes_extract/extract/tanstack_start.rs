use super::{
    helpers::binding_names, helpers::const_string, helpers::method_name, ServerRouteVisitor,
};
use crate::server_routes_extract::model::{Binding, Framework, RouteSite};
use crate::text::line_number;
use no_mistakes_ts_facts::ast::{member_property_name, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, ObjectPropertyKind, Program,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use std::collections::HashSet;

const TANSTACK_BINDING: &str = "TanStackStart";

impl ServerRouteVisitor<'_> {
    pub(super) fn collect_tanstack_start_routes(&mut self, program: &Program<'_>) {
        let (mut file_fns, mut server_fns, mut namespaces) =
            (HashSet::new(), HashSet::new(), HashSet::new());
        for import in &self.facts.imports {
            if !TANSTACK_SOURCES.contains(&import.source.as_str()) {
                continue;
            }
            match import.imported.as_str() {
                "createFileRoute" => {
                    file_fns.insert(import.local.clone());
                }
                "createServerFileRoute" => {
                    server_fns.insert(import.local.clone());
                }
                "*" => {
                    namespaces.insert(import.local.clone());
                }
                _ => {}
            }
        }
        if file_fns.is_empty() && server_fns.is_empty() && namespaces.is_empty() {
            return;
        }
        let mut scanner = TanstackScanner {
            visitor: self,
            file_fns,
            server_fns,
            namespaces,
            scopes: vec![(true, HashSet::new())],
            in_var: false,
            found: false,
        };
        scanner.visit_program(program);
        if scanner.found {
            self.facts
                .bindings
                .entry(TANSTACK_BINDING.to_string())
                .or_insert_with(|| Binding::new(Framework::TanstackStart, None));
        }
    }
}

struct TanstackScanner<'a, 'b> {
    visitor: &'a mut ServerRouteVisitor<'b>,
    file_fns: HashSet<String>,
    server_fns: HashSet<String>,
    namespaces: HashSet<String>,
    scopes: Vec<(bool, HashSet<String>)>,
    in_var: bool,
    found: bool,
}

impl TanstackScanner<'_, '_> {
    fn is_shadowed(&self, name: &str) -> bool {
        self.scopes.iter().any(|(_, names)| names.contains(name))
    }
    fn note(&mut self, name: &str) {
        let target = if self.in_var {
            self.scopes.iter_mut().rev().find(|(f, _)| *f)
        } else {
            self.scopes.last_mut()
        };
        if let Some((_, names)) = target {
            names.insert(name.to_string());
        }
    }
    fn note_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.note(&name);
        }
    }
    fn note_params(&mut self, params: &FormalParameters<'_>) {
        for p in &params.items {
            self.note_pattern(&p.pattern);
        }
        if let Some(rest) = &params.rest {
            self.note_pattern(&rest.rest.argument);
        }
    }
    fn matches_factory(&self, expr: &Expression<'_>, fns: &HashSet<String>, name: &str) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => {
                fns.contains(id.name.as_str()) && !self.is_shadowed(id.name.as_str())
            }
            expr => expr.as_member_expression().is_some_and(|m| {
                matches!(
                    unwrap_ts_wrappers(m.object()),
                    Expression::Identifier(id)
                        if self.namespaces.contains(id.name.as_str())
                            && !self.is_shadowed(id.name.as_str())
                ) && member_property_name(m).as_deref() == Some(name)
            }),
        }
    }
    fn factory_call_arg<'a>(
        &self,
        call: &'a CallExpression<'a>,
        server: bool,
    ) -> Option<&'a Expression<'a>> {
        let (fns, name) = if server {
            (&self.server_fns, "createServerFileRoute")
        } else {
            (&self.file_fns, "createFileRoute")
        };
        self.matches_factory(&call.callee, fns, name)
            .then(|| call.arguments.first().and_then(|a| a.as_expression()))
            .flatten()
    }
    fn server_route_arg<'a>(&self, expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        if let Some(arg) = self.factory_call_arg(call, true) {
            return Some(arg);
        }
        call.callee
            .as_member_expression()
            .and_then(|m| self.server_route_arg(m.object()))
    }
    fn route_path(&self, expr: &Expression<'_>) -> Option<String> {
        let expr = unwrap_ts_wrappers(expr);
        const_string(expr).or_else(|| match expr {
            Expression::Identifier(id) => self.visitor.const_strings.get(id.name.as_str()),
            _ => None,
        })
    }
    fn record_handlers(
        &mut self,
        call: &CallExpression<'_>,
        path_expr: &Expression<'_>,
        handlers_expr: &Expression<'_>,
    ) {
        let Some(raw_path) = self.route_path(path_expr) else {
            self.visitor.facts.diagnostics.push((
                line_number(self.visitor.source, call.span.start),
                "Unanalyzable TanStack Start server route path. Use a string literal or a const string so the route can be indexed.".to_owned(),
            ));
            return;
        };
        let Some(obj) = unwrap_handlers_object(handlers_expr) else {
            self.visitor.facts.diagnostics.push((
                line_number(self.visitor.source, handlers_expr.span().start),
                "Unanalyzable TanStack Start server route handlers. Use an object literal or createHandlers({...}) so methods can be indexed.".to_owned(),
            ));
            return;
        };
        let normalized = normalize_tanstack_path(&raw_path);
        for prop in &obj.properties {
            let ObjectPropertyKind::ObjectProperty(entry) = prop else {
                continue;
            };
            let Some(key) = property_key_name(&entry.key) else {
                continue;
            };
            let Some(method) = tanstack_method(&key) else {
                continue;
            };
            let query_params = self.visitor.query_params_from_handler(&entry.value);
            self.visitor.facts.routes.push(RouteSite {
                file: self.visitor.path.to_path_buf(),
                line: line_number(self.visitor.source, entry.span.start),
                binding: TANSTACK_BINDING.to_string(),
                method: method_name(method),
                raw_path: normalized.clone(),
                path: normalized.clone(),
                query_params,
                framework: Framework::TanstackStart,
                implicit_head: false,
            });
            self.found = true;
        }
    }
}

mod path;
mod support;
#[cfg(test)]
mod tests;
use path::{normalize_tanstack_path, tanstack_method, TANSTACK_SOURCES};
use support::unwrap_handlers_object;
