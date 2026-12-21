mod assigns;
mod batch;
pub mod bindings;
mod blocks;
mod conditions;
mod exprs;
mod operations;
mod paginator;
mod retry;
pub mod syntax;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoPaginationState};
use bindings::{Binding, Scope};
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
        module_scope: blocks::collect_module_scope(&module.body),
        in_function: false,
        loop_state: LoopState::None,
        retry: None,
    };
    walker.stmts(&module.body, &mut initial_scope());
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
    pub(super) in_function: bool,
    pub(super) loop_state: LoopState,
    retry: Option<retry::Proof>,
}

impl Walker<'_> {
    pub(super) fn stmts(&mut self, body: &[Stmt], scope: &mut Scope) {
        for (index, stmt) in body.iter().enumerate() {
            let prev = self.retry;
            if self.loop_state == LoopState::None {
                self.retry = retry::outside(&body[index..]);
            }
            self.stmt(stmt, scope);
            self.retry = prev;
        }
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &mut Scope) {
        match stmt {
            Stmt::Import(node) => bindings::apply_import(node, scope),
            Stmt::ImportFrom(node) => bindings::apply_import_from(node, scope),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                self.visit_binding_stmt(stmt, scope);
            }
            Stmt::FunctionDef(node) => self.visit_function(node, scope),
            Stmt::ClassDef(node) => self.visit_class(node, scope),
            Stmt::For(node) => self.visit_for(node, scope),
            Stmt::While(node) => self.visit_while(node, scope),
            Stmt::If(node) => self.visit_if(node, scope),
            Stmt::With(node) => self.visit_with(node, scope),
            Stmt::Try(node) => self.visit_try(node, scope),
            Stmt::Match(node) => self.visit_match(node, scope),
            Stmt::Expr(node) => self.expr(&node.value, scope),
            Stmt::Return(node) => {
                if let Some(val) = &node.value {
                    self.expr(val, scope);
                }
            }
            _ => {}
        }
    }

    fn visit_binding_stmt(&mut self, stmt: &Stmt, scope: &mut Scope) {
        match stmt {
            Stmt::Assign(node) => {
                let bound = self.resolve_assigned(&node.value, scope);
                for target in &node.targets {
                    blocks::assign_binding(target, bound.clone(), scope);
                }
            }
            Stmt::AnnAssign(node) => {
                let bound = node
                    .value
                    .as_ref()
                    .and_then(|val| self.resolve_assigned(val, scope));
                blocks::assign_binding(&node.target, bound, scope);
            }
            Stmt::AugAssign(node) => {
                self.expr(&node.value, scope);
                bindings::hide_target(&node.target, scope);
            }
            Stmt::Delete(node) => node
                .targets
                .iter()
                .for_each(|t| bindings::hide_target(t, scope)),
            _ => {}
        }
    }

    pub(super) fn in_loop(&mut self, state: LoopState, f: impl FnOnce(&mut Self)) {
        let prev = self.loop_state;
        self.loop_state = state;
        f(self);
        self.loop_state = prev;
    }

    fn resolve_assigned(&mut self, val: &Expr, scope: &Scope) -> Option<Binding> {
        if let Some((kind, pcall)) = paginator::paginate_call(val, scope) {
            let op_idx = self.record_paginate(pcall, kind, scope, true);
            self.expr(val, scope);
            return op_idx.map(Binding::PageIterator);
        }
        self.expr(val, scope);
        bindings::resolve_expr(val, scope)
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
        exprs::walk_expr(self, expr, scope);
    }
}

fn initial_scope() -> Scope {
    Scope::from([("range".to_owned(), Binding::BuiltinRange)])
}
