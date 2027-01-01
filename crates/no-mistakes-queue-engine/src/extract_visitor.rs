use crate::extract_helpers::JobFrame;
use crate::extract_model::FileData;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BinaryExpression, BlockStatement,
    CallExpression, CatchClause, Class, ComputedMemberExpression, ExportAllDeclaration,
    ExportDeclaration, ExportDefaultDeclaration, ExportFromDeclaration, ExportNamedDeclaration,
    Function, FunctionBody, IdentifierReference, ImportDeclaration, ImportExpression,
    NewExpression, Statement, StaticBlock, StaticMemberExpression, SwitchStatement, ThrowStatement,
    VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::{scope::ScopeFlags, symbol::SymbolId};
use std::collections::{HashMap, HashSet};
use std::path::Path;
mod bindings;
mod branches;
mod commonjs;
mod enqueue_calls;
pub(super) mod forwarding;
mod helpers;
mod import_reference;
mod owners;
mod processor;
pub(crate) use processor::{arms, ProcessorBindings};
mod queue_bindings;
mod rate_limit;
pub(super) use rate_limit::State as RateLimitState;
mod wait_wrappers;
mod waits;
mod worker_sites;
pub(super) struct QueueVisitor<'a> {
    pub path: &'a Path,
    pub source: &'a str,
    pub facts: FileData,
    pub sender_imports: crate::enqueue_wrapper::returned::imports::Pending<'a>,
    pub processor_consts: ProcessorBindings<'a>,
    pub const_strings: HashMap<String, String>,
    pub dispatch_strings: FxHashMap<SymbolId, String>,
    pub job_id_consts: FxHashMap<SymbolId, String>,
    pub job_id_flows: FxHashSet<SymbolId>,
    pub job_id_queues: FxHashSet<SymbolId>,
    pub job_id_pending: Vec<super::extract_job_id::PendingCheck>,
    pub binding_is_const: bool,
    pub queue_classes: HashSet<String>,
    pub worker_classes: HashSet<String>,
    pub flow_classes: HashSet<String>,
    pub flow_bindings: HashSet<u32>,
    pub non_queue_declarations: HashSet<u32>,
    pub configured_factory_names: &'a [String],
    pub roles: &'a no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
    pub queue_name_index: HashMap<String, usize>,
    pub wrapper_mutations: super::enqueue_wrapper::Mutations,
    pub wrapper_factories: super::enqueue_wrapper::Factories<'a>,
    pub forwarding: FxHashMap<u32, forwarding::Forwarding>,
    pub enqueue_factories: HashMap<String, (usize, usize, Option<usize>)>,
    pub worker_factories: HashMap<String, (usize, usize)>,
    pub scheduler_factories: FxHashMap<SymbolId, usize>,
    pub object_bindings: super::object_bindings::ObjectBindings<'a>,
    pub fields: super::class_fields::FieldQueues<'a>,
    pub job_frames: Vec<JobFrame>,
    pub record_waits: bool,
    pub scoping: Option<&'a oxc_semantic::Scoping>,
    pub wait_aliases: FxHashMap<SymbolId, u32>,
    pub current_case: Option<crate::dedup_case::DedupCase>,
    pub entry_guard: Option<u32>,
    pub sweep_labels: Vec<String>,
    pub single_flight: super::single_flight::State,
    pub queue_require: bool,
    pub requires: no_mistakes_ts_facts::commonjs::Requires<'a>,
    pub namespace_imports: HashMap<String, String>,
    pub processor_spans: Vec<(u32, u32, u32)>, // (start, end, worker declaration start)
    pub claimed_processors: Vec<usize>,
    pub active_processor: Option<u32>, // Function start of its parameters.
    pub workers: owners::WorkerOwners,
    pub dispatch_scopes: HashSet<u32>, // Functions that noted a job.
    pub function_stack: Vec<u32>,
    pub top_level_callables: u32,
    pub worker_rate_limit: super::extract_worker_rate_limit::State,
    pub shared_rate_limit: rate_limit::State,
}
impl<'a> Visit<'a> for QueueVisitor<'a> {
    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        self.register_import(import);
        walk::walk_import_declaration(self, import);
    }
    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.note_namespace_source(&import.source);
        walk::walk_import_expression(self, import);
    }
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        self.note_wait_variable(decl);
        crate::extract_processor::work::declaration(self, decl);
        super::extract_processor::note_string(self, decl);
        super::extract_job_id::note_const(self, decl);
        super::single_flight::note_variable(self, decl);
        self.note_rate_limit_const(decl);
        self.note_variable(decl);
    }
    fn visit_throw_statement(&mut self, stmt: &ThrowStatement<'a>) {
        self.note_rate_limit_throw(stmt);
        crate::extract_processor::note_throw(self, &stmt.argument);
        walk::walk_throw_statement(self, stmt);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.note_call(call);
        walk::walk_call_expression(self, call);
    }
    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        self.note_new_expression(new_expr);
        walk::walk_new_expression(self, new_expr);
    }
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.note_callable_default(expr);
        super::extract_worker_rate_limit::note_assignment(self, expr);
        walk::walk_assignment_expression(self, expr);
    }
    fn visit_export_named_declaration(&mut self, decl: &ExportNamedDeclaration<'a>) {
        super::extract_factory::note_export(self, decl);
        walk::walk_export_named_declaration(self, decl);
    }
    fn visit_export_from_declaration(&mut self, decl: &ExportFromDeclaration<'a>) {
        super::extract_factory::note_export_from(self, decl);
        walk::walk_export_from_declaration(self, decl);
    }
    fn visit_export_all_declaration(&mut self, decl: &ExportAllDeclaration<'a>) {
        super::extract_factory::note_export_all(self, decl);
        walk::walk_export_all_declaration(self, decl);
    }
    fn visit_export_declaration(&mut self, decl: &ExportDeclaration<'a>) {
        super::extract_factory::note_exported_declaration(self, decl);
        walk::walk_export_declaration(self, decl);
    }
    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        super::extract_factory::note_export_default(self, decl);
        super::extract_worker_rate_limit::note_export_default(self, decl);
        walk::walk_export_default_declaration(self, decl);
    }
    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        self.note_namespace_params(func.span, &func.params);
        self.note_wait_function(func);
        super::extract_factory::visit_function(self, func, flags);
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.note_namespace_params(arrow.span, &arrow.params);
        super::extract_factory::visit_arrow(self, arrow);
    }
    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        branches::visit_switch(self, stmt);
    }
    fn visit_statements(&mut self, statements: &oxc_allocator::Vec<'a, Statement<'a>>) {
        branches::statements(self, statements);
    }
    fn visit_if_statement(&mut self, branch: &oxc_ast::ast::IfStatement<'a>) {
        branches::visit_branch(self, branch);
    }
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        self.note_const_declaration(decl);
    }
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        super::extract_factory::visit_block(self, block);
    }
    fn visit_binary_expression(&mut self, expr: &BinaryExpression<'a>) {
        super::extract_processor::visit_binary(self, expr);
    }
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        super::extract_processor::visit_member(self, member);
    }
    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        super::extract_processor::visit_computed_member(self, member);
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.note_factory_reference(id.name.as_str());
        super::extract_processor::visit_identifier(self, id);
    }
    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        super::extract_factory::visit_body(self, body);
    }
    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        super::extract_factory::visit_catch(self, clause);
    }
    fn visit_class(&mut self, class: &Class<'a>) {
        self.note_namespace_fields(class);
        super::extract_factory::visit_class(self, class);
    }
    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        super::extract_factory::visit_static_block(self, block);
    }
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        if let Statement::ReturnStatement(ret) = stmt {
            super::extract_processor::note_return(self, ret.argument.as_ref());
        }
        match stmt {
            Statement::ForStatement(it) => super::extract_factory::visit_for(self, it),
            Statement::ForInStatement(it) => super::extract_factory::visit_for_in(self, it),
            Statement::ForOfStatement(it) => super::extract_factory::visit_for_of(self, it),
            _ => walk::walk_statement(self, stmt),
        }
    }
}
