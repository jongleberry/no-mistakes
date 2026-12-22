mod assigns;
mod batch;
pub mod bindings;
mod blocks;
mod conditions;
mod exprs;
mod module_scope;
mod operations;
mod paginator;
mod response;
mod retry;
pub mod scope_flow;
mod sign;
pub mod syntax;
mod tails;
mod uncertain;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoPaginationState};
use bindings::Scope;
use operations::{build_operation, LoopState};
use ruff_python_ast::{Expr, ExprCall, ModModule, Stmt};
use ruff_text_size::Ranged;
use std::collections::HashSet;

pub fn extract(file: &str, source: &str, module: Option<&ModModule>) -> DynamoFileFacts {
    let mut facts = DynamoFileFacts {
        file: file.to_owned(),
        language: DynamoLanguage::Python,
        operations: Vec::new(),
        unresolved_send_lines: Vec::new(),
        parse_error: None,
    };
    let Some(module) = module else {
        if source.contains("boto3") {
            facts.parse_error = Some("Could not parse Python source".to_owned());
        }
        return facts;
    };
    let mut walker = Walker {
        file,
        source,
        facts: &mut facts,
        handled_paginates: HashSet::new(),
        tainted_page_iters: HashSet::new(),
        module_scope: Scope::new(),
        collect_only: true,
        in_function: false,
        loop_state: LoopState::None,
        loop_exits: None,
        try_states: None,
        retry: None,
        tails: Default::default(),
    };
    walker.collect_module_scope(&module.body);
    walker.collect_only = false;
    walker.scope_body(&module.body, &mut bindings::initial_scope());
    facts.unresolved_send_lines.sort_unstable();
    facts.unresolved_send_lines.dedup();
    facts
}

pub(super) struct Walker<'a> {
    pub(super) file: &'a str,
    pub(super) source: &'a str,
    pub(super) facts: &'a mut DynamoFileFacts,
    pub(super) handled_paginates: HashSet<u32>,
    pub(super) tainted_page_iters: HashSet<usize>,
    pub(super) module_scope: Scope,
    pub(super) collect_only: bool,
    pub(super) in_function: bool,
    pub(super) loop_state: LoopState,
    pub(super) loop_exits: Option<scope_flow::LoopExits<bindings::Binding>>,
    pub(super) try_states: Option<Scope>,
    retry: Option<retry::Proof>,
    tails: std::collections::HashMap<u32, crate::native_retry::Path>,
}

impl Walker<'_> {
    pub(super) fn stmt(&mut self, stmt: &Stmt, scope: &mut Scope) {
        match stmt {
            Stmt::Import(node) => bindings::apply_import(node, scope),
            Stmt::ImportFrom(node) => bindings::apply_import_from(node, scope),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                self.visit_binding_stmt(stmt, scope);
            }
            Stmt::TypeAlias(node) => {
                // Deliberately skip lazy PEP 695 `value` and `type_params`.
                scope_flow::hide_target(&node.name, scope);
            }
            Stmt::FunctionDef(node) => self.visit_function(node, scope),
            Stmt::ClassDef(node) => self.visit_class(node, scope),
            Stmt::For(node) => self.visit_for(node, scope),
            Stmt::While(node) => self.visit_while(node, scope),
            Stmt::If(node) => self.visit_if(node, scope),
            Stmt::With(node) => self.visit_with(node, scope),
            Stmt::Try(node) => self.visit_try(node, scope),
            Stmt::Match(node) => self.visit_match(node, scope),
            Stmt::Expr(node) => self.eval_expr(&node.value, scope, false),
            Stmt::Return(node) => {
                if let Some(val) = &node.value {
                    self.eval_expr(val, scope, false);
                }
            }
            Stmt::Raise(node) => {
                for expr in [node.exc.as_deref(), node.cause.as_deref()]
                    .into_iter()
                    .flatten()
                {
                    self.eval_expr(expr, scope, false);
                }
            }
            Stmt::Assert(node) => {
                self.eval_expr(&node.test, scope, false);
                if let Some(msg) = &node.msg {
                    self.eval_expr(msg, scope, true);
                }
            }
            Stmt::Break(_) => {
                if let Some(exits) = &mut self.loop_exits {
                    exits.record_break(scope);
                }
            }
            Stmt::Continue(_) => {
                if let Some(exits) = &mut self.loop_exits {
                    exits.record_continue(scope);
                }
            }
            // Deliberately skipped: no executable expressions or local rebindings.
            Stmt::Global(_) | Stmt::Nonlocal(_) | Stmt::Pass(_) | Stmt::IpyEscapeCommand(_) => {}
        }
        scope_flow::record_if_active(&mut self.try_states, scope);
    }

    pub(super) fn in_loop(&mut self, state: LoopState, f: impl FnOnce(&mut Self)) {
        let prev = self.loop_state;
        self.loop_state = state;
        f(self);
        self.loop_state = prev;
    }

    pub(super) fn finish_page_iter(&mut self, op_idx: usize, bounded: bool) {
        if bounded && !self.tainted_page_iters.contains(&op_idx) {
            self.facts.operations[op_idx].pagination = DynamoPaginationState::Unknown;
        } else {
            self.taint_page_iter(op_idx);
        }
    }

    pub(super) fn taint_page_iter(&mut self, op_idx: usize) {
        self.tainted_page_iters.insert(op_idx);
        self.facts.operations[op_idx].pagination = DynamoPaginationState::UnboundedPaginator;
    }

    pub(super) fn record_paginate(
        &mut self,
        call: &ExprCall,
        kind: crate::facts::DynamoOpKind,
        scope: &Scope,
        unbounded: bool,
    ) -> Option<usize> {
        let unbounded = unbounded && !paginator::is_max_items_capped(call);
        self.handled_paginates.insert(call.range().start().to_u32());
        match build_operation(
            self.file,
            self.source,
            call,
            kind,
            None,
            scope,
            self.loop_state,
        ) {
            Some(mut op) => {
                op.pagination = if unbounded {
                    DynamoPaginationState::UnboundedPaginator
                } else {
                    DynamoPaginationState::Unknown
                };
                let idx = self.facts.operations.len();
                self.facts.operations.push(op);
                Some(idx)
            }
            None => {
                self.facts.unresolved_send_lines.push(syntax::line_number(
                    self.source,
                    call.range().start().to_u32(),
                ));
                None
            }
        }
    }

    pub(super) fn expr(&mut self, expr: &Expr, scope: &Scope) {
        if !self.collect_only {
            exprs::walk_expr(self, expr, scope);
        }
    }
}
