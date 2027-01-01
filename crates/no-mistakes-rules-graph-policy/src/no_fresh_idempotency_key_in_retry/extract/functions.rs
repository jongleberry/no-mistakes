use super::super::facts::{ExprFact, FnFacts, FnId, LocalBinding, SymId};
use super::body::ExtractCtx;
use oxc_ast::ast::{ArrowFunctionBody, BindingPattern, FormalParameter, Function, Statement};

fn exits(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(exits),
        Statement::IfStatement(branch) => {
            exits(&branch.consequent) && branch.alternate.as_ref().is_some_and(exits)
        }
        _ => false,
    }
}

impl ExtractCtx<'_, '_> {
    fn extract_function_body(&mut self, child: FnId, body: &[Statement<'_>]) {
        self.extract_stmts(child, body, false, None, None);
        let returns = &mut self.facts.functions[child].returns;
        if !returns.is_empty() && !body.iter().any(exits) {
            returns.push(ExprFact::Unknown);
        }
    }

    pub(super) fn extract_fn_decl(&mut self, parent: FnId, func: &Function<'_>) {
        if func.body.is_none() {
            return;
        }
        let name = func.id.as_ref().map(|id| id.name.to_string());
        let child = self.extract_fn_expr(parent, func, name);
        if let Some(id) = &func.id {
            if super::callee::is_reassigned(self.scoping, id.symbol_id()) {
                return;
            }
            self.facts
                .local_fns
                .insert(id.symbol_id().index() as SymId, child);
            self.facts.functions[parent]
                .locals
                .insert(id.symbol_id().index() as SymId, LocalBinding::Fn(child));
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
        let child = self.alloc_fn(parent, label, func.span.start as usize, &func.params.items);
        if let Some(body) = &func.body {
            self.extract_function_body(child, &body.statements);
        }
        child
    }

    pub(super) fn extract_arrow(
        &mut self,
        parent: FnId,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>,
        name: Option<String>,
    ) -> FnId {
        let child = self.alloc_fn(parent, name, arrow.span.start as usize, &arrow.params.items);
        match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                self.extract_function_body(child, &body.statements);
            }
            _ => {
                if let Some(expr) = arrow.body.as_expression() {
                    let fact = self.expr_fact(child, expr);
                    self.facts.functions[child].returns.push(fact);
                    self.walk_expr(child, expr, false, None, None);
                }
            }
        }
        child
    }

    fn alloc_fn(
        &mut self,
        parent: FnId,
        name: Option<String>,
        offset: usize,
        params: &[FormalParameter<'_>],
    ) -> FnId {
        let id = self.facts.functions.len();
        let param_syms = params
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(ident) => {
                    let symbol = ident.symbol_id().index() as SymId;
                    self.record_receiver(symbol, param.type_annotation.as_deref(), None);
                    Some(symbol)
                }
                _ => None,
            })
            .collect();
        self.facts.functions.push(FnFacts {
            parent: Some(parent),
            name,
            line: offset,
            params: param_syms,
            ..FnFacts::default()
        });
        id
    }
}
