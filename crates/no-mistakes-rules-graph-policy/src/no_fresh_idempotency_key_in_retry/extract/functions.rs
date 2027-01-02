//! Reserve function identities when referenced. Only the visitor enters their bodies.
use super::super::facts::{ExprFact, FnFacts, FnId, LocalBinding, SymId};
use super::body::{ExtractCtx, Frame};
use super::callee::{ident_symbol, is_reassigned, is_unbound_arguments};
use oxc_ast::ast::{ArrowFunctionExpression, Expression, FormalParameters, Function};

impl ExtractCtx<'_, '_> {
    pub(super) fn enclosing_arguments_fn(&self) -> FnId {
        let mut target = self.frame.id;
        while self.facts.functions[target].is_arrow {
            let Some(parent) = self.facts.functions[target].parent else {
                break;
            };
            target = parent;
        }
        target
    }

    pub(super) fn mark_reads_arguments(&mut self) {
        let target = self.enclosing_arguments_fn();
        self.facts.functions[target].reads_arguments = true;
    }

    pub(super) fn mark_mutated_expr(&mut self, expr: &Expression<'_>) {
        if let Some(sym) = ident_symbol(self.scoping, expr) {
            self.facts.mutated_params.insert(sym);
        } else if is_unbound_arguments(self.scoping, expr) {
            let target = self.enclosing_arguments_fn();
            self.facts.functions[target].mutated_arguments = true;
        }
    }

    pub(super) fn record_return(&mut self, arg: Option<&Expression<'_>>) {
        let id = self.frame.id;
        let value = arg.map_or(ExprFact::Unknown, |arg| self.expr_fact(id, arg));
        self.facts.functions[id].returns.push(value);
    }

    pub(super) fn register_decl(&mut self, parent: FnId, child: FnId, func: &Function<'_>) {
        if let Some(id) = &func.id {
            if is_reassigned(self.scoping, id.symbol_id()) {
                return;
            }
            let symbol = id.symbol_id().index() as SymId;
            self.facts.local_fns.insert(symbol, child);
            self.facts.functions[parent]
                .locals
                .insert(symbol, LocalBinding::Fn(child));
            if self.scoping.symbol_scope_id(id.symbol_id()) == self.scoping.root_scope_id() {
                self.facts.module_fns.insert(id.name.to_string(), child);
            }
        }
    }

    pub(super) fn extract_fn_expr(
        &mut self,
        parent: FnId,
        func: &Function<'_>,
        name: Option<String>,
    ) -> FnId {
        let label = name.or_else(|| func.id.as_ref().map(|id| id.name.to_string()));
        self.reserve(parent, label, func.span.start, false)
    }
    pub(super) fn extract_arrow(
        &mut self,
        parent: FnId,
        arrow: &ArrowFunctionExpression<'_>,
        name: Option<String>,
    ) -> FnId {
        self.reserve(parent, name, arrow.span.start, true)
    }
    fn reserve(&mut self, parent: FnId, name: Option<String>, offset: u32, is_arrow: bool) -> FnId {
        *self.functions.entry(offset).or_insert_with(|| {
            let id = self.facts.functions.len();
            self.facts.functions.push(FnFacts {
                parent: Some(parent),
                name,
                line: offset as usize,
                is_arrow,
                ..FnFacts::default()
            });
            id
        })
    }

    pub(super) fn enter_function(&mut self, id: FnId, params: &FormalParameters<'_>) -> Frame {
        let previous = std::mem::replace(
            &mut self.frame,
            Frame {
                id,
                ..Frame::default()
            },
        );
        for (index, param) in params.items.iter().enumerate() {
            self.record_parameter(id, index, param);
        }
        if let Some(rest) = &params.rest {
            self.record_rest_parameter(id, params.items.len(), &rest.rest.argument);
        }
        previous
    }
}
