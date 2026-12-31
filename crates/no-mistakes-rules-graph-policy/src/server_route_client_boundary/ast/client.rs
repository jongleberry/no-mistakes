mod exports;
mod factories;
use no_mistakes_core::codebase::ts_source::facts::react_analysis::ClientKind;
mod assignment;
mod branches;
mod calls;
mod declarations;
mod modules;
mod patterns;
mod scopes;
mod uncertainty;
mod visit;

use modules::{is_client_factory_member, is_client_http_module};
use oxc_ast::ast::{BindingPattern, Expression, Program};
use oxc_ast_visit::Visit;
use patterns::binding_names;
use scopes::ClientScopes;

const HTTP_VERBS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "del", "head", "options", "all",
];

fn is_client_method_name(name: &str) -> bool {
    HTTP_VERBS.contains(&name) || name == "request"
}

pub(in crate::server_route_client_boundary) fn client_call_lines_from_program(
    source: &str,
    program: &Program<'_>,
    scope: Option<no_mistakes_core::codebase::ts_source::facts::react_analysis::BoundaryScope<'_>>,
) -> super::super::FileFacts {
    let mut visitor = ClientHttpVisitor::new(source);
    visitor.boundary = scope;
    let scope = scope.map(|s| s.scope);
    visitor.requires = no_mistakes_ts_facts::commonjs::Requires::new(scope);
    visitor.index_exports(program);
    visitor.visit_program(program);
    visitor.finish_exports();
    visitor.lines.sort_unstable();
    visitor.lines.dedup();
    super::super::FileFacts {
        commonjs_clients: visitor.commonjs_exports(),
        required_clients: visitor.required,
        client_call_lines: visitor.lines,
        unresolved_receivers: visitor.unresolved,
        pending_clients: visitor.pending,
        client_exports: visitor.exports,
        client_results: visitor.results,
        ..Default::default()
    }
}

struct ClientHttpVisitor<'a> {
    source: &'a str,
    scopes: ClientScopes,
    boundary:
        Option<no_mistakes_core::codebase::ts_source::facts::react_analysis::BoundaryScope<'a>>,
    unresolved: Vec<(usize, String)>,
    requires: no_mistakes_ts_facts::commonjs::Requires<'a>,
    commonjs: exports::CommonJs,
    required: Vec<(usize, String, String, ClientKind)>,
    in_var_declaration: bool,
    lines: Vec<usize>,
    exports: Vec<(String, ClientKind, bool)>,
    factory_bodies: std::collections::HashMap<u32, Vec<String>>,
    created_client: bool,
    results: Vec<(String, String, ClientKind)>,
    reassigned: std::collections::HashSet<String>,
    pending: Vec<(usize, String, ClientKind)>,
}

impl<'a> ClientHttpVisitor<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            scopes: ClientScopes::new(),
            boundary: None,
            unresolved: Vec::new(),
            requires: Default::default(),
            commonjs: Default::default(),
            required: Vec::new(),
            in_var_declaration: false,
            lines: Vec::new(),
            factory_bodies: Default::default(),
            created_client: false,
            results: Vec::new(),
            reassigned: Default::default(),
            pending: Vec::new(),
            exports: Vec::new(),
        }
    }

    fn enter_scope(&mut self, tracks_var_bindings: bool) {
        self.scopes.enter(tracks_var_bindings);
    }

    fn leave_scope(&mut self) {
        self.scopes.leave();
    }

    fn add_client_name(&mut self, name: String) {
        self.scopes.add_client_name(name, self.in_var_declaration);
    }

    fn add_client_callee_name(&mut self, name: String) {
        self.scopes
            .add_client_callee_name(name, self.in_var_declaration);
    }

    fn add_client_factory_callee_name(&mut self, name: String) {
        self.scopes
            .add_client_factory_callee_name(name, self.in_var_declaration);
    }

    fn shadow_name(&mut self, name: String) {
        self.scopes.shadow_name(name, self.in_var_declaration);
    }

    fn is_shadowed_name(&self, name: &str) -> bool {
        self.scopes.is_shadowed_name(name)
    }

    fn assign_client_name(&mut self, name: String) {
        self.scopes.assign_client_name(name);
    }

    fn assign_client_callee_name(&mut self, name: String) {
        self.scopes.assign_client_callee_name(name);
    }

    fn assign_client_factory_callee_name(&mut self, name: String) {
        self.scopes.assign_client_factory_callee_name(name);
    }

    fn assign_shadow_name(&mut self, name: String) {
        self.scopes.assign_shadow_name(name);
    }

    fn is_client_name(&self, name: &str) -> bool {
        self.scopes.is_client_name(name)
    }

    fn is_client_callee_name(&self, name: &str) -> bool {
        self.scopes.is_client_callee_name(name)
    }

    fn is_client_factory_callee_name(&self, name: &str) -> bool {
        self.scopes.is_client_factory_callee_name(name)
    }

    fn client_expr(&self, expr: &Expression<'_>) -> bool {
        let expr = expr.get_inner_expression();
        match expr {
            Expression::Identifier(id) => self.is_client_name(id.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                if self.client_module_expr(&member.object) {
                    return self.client_module_member_expr(member);
                }
                self.client_expr(&member.object)
            }
            Expression::ChainExpression(chain) => chain
                .expression
                .as_member_expression()
                .is_some_and(|member| self.client_expr(member.object())),
            Expression::CallExpression(call) => {
                self.client_module_expr(expr)
                    || match call.callee.get_inner_expression() {
                        Expression::Identifier(id) => {
                            self.is_client_factory_callee_name(id.name.as_str())
                        }
                        Expression::StaticMemberExpression(member) => {
                            is_client_factory_member(member.property.name.as_str())
                                && self.client_expr(&member.object)
                        }
                        _ => false,
                    }
            }
            _ => false,
        }
    }

    fn mark_binding_pattern_shadowed(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.shadow_name(name);
        }
    }

    fn mark_parameters_shadowed(&mut self, params: &oxc_ast::ast::FormalParameters<'_>) {
        for param in &params.items {
            if binding_names(&param.pattern).iter().any(|n| n == "require") {
                self.scopes.require_parameter();
            }
            self.mark_binding_pattern_shadowed(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.mark_binding_pattern_shadowed(&rest.rest.argument);
        }
    }
}
