//! Reserve function identities when referenced. Only the visitor enters their bodies.
use super::super::facts::{ExprFact, FnFacts, FnId, LocalBinding, SymId};
use super::body::{ExtractCtx, Frame};
use oxc_ast::ast::{ArrowFunctionExpression, Expression, FormalParameters, Function};
use oxc_syntax::scope::ScopeId;

impl ExtractCtx<'_, '_> {
    pub(super) fn record_return(&mut self, arg: Option<&Expression<'_>>) {
        let id = self.frame.id;
        let value = arg.map_or(ExprFact::Unknown, |arg| self.expr_fact(id, arg));
        self.facts.functions[id].returns.push(value);
    }

    pub(super) fn register_decl(&mut self, parent: FnId, child: FnId, func: &Function<'_>) {
        if let Some(id) = &func.id {
            if super::callee::is_reassigned(self.scoping, id.symbol_id()) {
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
        self.reserve(parent, label, func.span.start)
    }
    pub(super) fn extract_arrow(
        &mut self,
        parent: FnId,
        arrow: &ArrowFunctionExpression<'_>,
        name: Option<String>,
    ) -> FnId {
        self.reserve(parent, name, arrow.span.start)
    }
    fn reserve(&mut self, parent: FnId, name: Option<String>, offset: u32) -> FnId {
        *self.functions.entry(offset).or_insert_with(|| {
            let id = self.facts.functions.len();
            self.facts.functions.push(FnFacts {
                parent: Some(parent),
                name,
                line: offset as usize,
                ..FnFacts::default()
            });
            id
        })
    }

    pub(super) fn enter_function(
        &mut self,
        id: FnId,
        scope: ScopeId,
        params: &FormalParameters<'_>,
    ) -> Frame {
        let previous = std::mem::replace(
            &mut self.frame,
            Frame {
                id,
                scope: Some(scope),
                ..Frame::default()
            },
        );
        for (index, param) in params.items.iter().enumerate() {
            self.record_parameter(id, index, param);
        }
        previous
    }
}
