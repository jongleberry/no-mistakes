mod bindings;
mod bun;
mod bun_state;
mod commonjs;
mod const_strings;
mod factory;
mod fastify;
mod filesystem;
mod helpers;
mod hono;
mod imports;
mod literals;
mod mounting;
mod named_handlers;
mod nestjs;
mod query_params;
mod records;
mod shape;
mod tanstack_start;
#[cfg(test)]
mod tests;
use crate::server_routes_extract::model::FileFacts;
pub use commonjs::is_client_http_module;
use helpers::{const_string, VERBS};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, CallExpression, CatchClause,
    ExportDefaultDeclaration, ExportNamedDeclaration, ForInStatement, ForOfStatement, ForStatement,
    Function, ImportOrExportKind, Statement, SwitchStatement, TSImportEqualsDeclaration,
    VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
pub use shape::has_server_route_shape_from_program;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
pub fn extract_program(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> FileFacts {
    let mut visitor = ServerRouteVisitor::new(path, source, program);
    visitor.visit_with_named_handlers(program);
    visitor.resolve_hono_aliases();
    visitor.apply_mounts(program);
    visitor.filesystem_facts(program);
    visitor.collect_tanstack_start_routes(program);
    visitor.classify_commonjs_middleware(program);
    visitor.facts
}
pub(super) struct ServerRouteVisitor<'a> {
    pub(super) path: &'a Path,
    pub(super) source: &'a str,
    pub(super) facts: FileFacts,
    pending_register: Option<Box<super::model::RegisterCallback>>,
    commonjs_function: Option<oxc_span::Span>,
    direct_statements: HashSet<oxc_span::Span>,
    const_strings: const_strings::ConstStringScopes,
    pub(super) express_names: HashSet<String>,
    commonjs_plugins: HashMap<String, (String, String)>,
    plugin_params: HashMap<u32, String>,
    runtime: fastify::Runtime,
    pub(super) fastify_names: HashSet<String>,
    pub(super) hono_names: HashSet<String>,
    pub(super) koa_router_names: HashSet<String>,
    pub(super) path_match_names: HashSet<String>,
    pub(super) api_server_names: HashSet<String>,
    pub(super) client_http_names: HashSet<String>,
    pub(super) named_handler_query_params: HashMap<String, BTreeSet<String>>,
    hono: hono::HonoState,
    bun: bun_state::BunServeState,
}
impl<'a> Visit<'a> for ServerRouteVisitor<'a> {
    fn visit_statements(&mut self, statements: &oxc_allocator::ArenaVec<'a, Statement<'a>>) {
        self.const_strings.hoist_functions(statements);
        walk::walk_statements(self, statements);
    }
    fn visit_import_declaration(&mut self, import: &oxc_ast::ast::ImportDeclaration<'a>) {
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        if let Some(specifiers) = &import.specifiers {
            for specifier in specifiers {
                self.record_import(&source, specifier);
            }
        }
        walk::walk_import_declaration(self, import);
    }
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        self.visit_bun_var_decl(decl);
    }
    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        let init = decl.init.as_ref();
        let commonjs_source = init.and_then(|init| commonjs::server_module_from_require(init));
        if let Some(init) = init {
            self.record_destructured_bindings(&decl.id, init);
        }
        // Clear shadowed names before binding destructured CommonJS imports.
        self.const_strings.record_declarator(&decl.id, init);
        self.const_strings.enter_loop(&decl.id);
        let mut bun_bound = commonjs_source
            .as_deref()
            .map(|source| self.record_commonjs_pattern(&decl.id, source))
            .unwrap_or_default();
        let name = helpers::binding_name(&decl.id);
        if commonjs_source.as_deref() == Some("bun") {
            if let Some(local) = &name {
                bun_bound.insert(local.clone());
            }
        }
        self.bun.note_pattern_excluding(&decl.id, &bun_bound);
        if let (Some(name), Some(init)) = (name, init) {
            self.record_initialized_binding(&name, init, commonjs_source.as_deref());
            self.walk_factory_declarator(decl, &name);
        } else {
            walk::walk_variable_declarator(self, decl);
        }
    }
    fn visit_ts_import_equals_declaration(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        if import.import_kind == ImportOrExportKind::Value {
            self.record_ts_import_equals(import);
        }
        walk::walk_ts_import_equals_declaration(self, import);
    }
    fn visit_export_named_declaration(&mut self, export: &ExportNamedDeclaration<'a>) {
        if self.const_strings.module_scope() && !export.export_kind.is_type() {
            self.record_named_exports(&export.specifiers, None);
        }
        walk::walk_export_named_declaration(self, export);
    }
    fn visit_export_declaration(&mut self, export: &oxc_ast::ast::ExportDeclaration<'a>) {
        walk::walk_export_declaration(self, export);
        if self.const_strings.module_scope() {
            self.record_export_variables(export);
        }
    }
    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        self.visit_default_export(export);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.const_strings.note_callback(call);
        self.record_bun_serve(call);
        if self.fastify_call(call) {
            return;
        }
        self.record_call(call);
        walk::walk_call_expression(self, call);
    }
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.plugin_assignment(expr);
        self.record_commonjs_export(expr);
        self.const_strings.clear_assignment_target(&expr.left);
        walk::walk_assignment_expression(self, expr);
        self.reassign(expr);
    }
    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_semantic::ScopeFlags) {
        self.visit_factory_function(func, flags);
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.visit_bun_arrow(arrow);
    }
    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.visit_bun_catch(clause);
    }
    fn visit_ts_module_block(&mut self, block: &oxc_ast::ast::TSModuleBlock<'a>) {
        self.visit_bun_block(|this| walk::walk_ts_module_block(this, block));
    }
    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        self.visit_bun_block(|this| walk::walk_function_body(this, body));
    }
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.visit_bun_block(|this| walk::walk_block_statement(this, block));
    }
    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.visit_bun_block(|this| walk::walk_for_statement(this, stmt));
    }
    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.visit_bun_block(|this| walk::walk_for_in_statement(this, stmt));
    }
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.const_strings.note_loop(stmt);
        self.visit_bun_block(|this| walk::walk_for_of_statement(this, stmt));
    }
    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_bun_block(|this| walk::walk_switch_statement(this, stmt));
    }
    fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
        self.record_nestjs_class(class);
        self.visit_bun_class(class);
    }
}
