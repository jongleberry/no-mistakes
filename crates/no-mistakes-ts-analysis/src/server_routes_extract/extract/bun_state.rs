use super::{helpers::binding_names, ServerRouteVisitor};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingIdentifier, BindingPattern, CatchClause, FormalParameters,
    Function, FunctionType,
};
use oxc_ast_visit::walk;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) struct BunShadowSnapshot {
    shadowed_bun: bool,
    shadowed_global_this: bool,
}

#[derive(Default)]
pub(super) struct BunServeState {
    pub(super) bun_module_names: HashSet<String>,
    pub(super) bun_serve_names: HashSet<String>,
    shadowed_bun: bool,
    shadowed_global_this: bool,
}

impl BunServeState {
    pub(super) fn is_bun_shadowed(&self) -> bool {
        self.shadowed_bun
    }

    pub(super) fn is_global_this_shadowed(&self) -> bool {
        self.shadowed_global_this
    }

    pub(super) fn enter_scope(&self) -> BunShadowSnapshot {
        BunShadowSnapshot {
            shadowed_bun: self.shadowed_bun,
            shadowed_global_this: self.shadowed_global_this,
        }
    }

    pub(super) fn leave_scope(&mut self, snapshot: BunShadowSnapshot) {
        self.shadowed_bun = snapshot.shadowed_bun;
        self.shadowed_global_this = snapshot.shadowed_global_this;
    }

    pub(super) fn note_binding(&mut self, name: &str) {
        if name == "Bun" {
            self.shadowed_bun = true;
        } else if name == "globalThis" {
            self.shadowed_global_this = true;
        }
    }

    fn note_ident(&mut self, ident: Option<&BindingIdentifier<'_>>) {
        if let Some(ident) = ident {
            self.note_binding(ident.name.as_str());
        }
    }

    pub(super) fn note_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.note_binding(&name);
        }
    }

    fn note_params(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            self.note_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.note_pattern(&rest.rest.argument);
        }
    }
}

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn visit_bun_function(
        &mut self,
        func: &Function<'a>,
        flags: oxc_semantic::ScopeFlags,
    ) {
        let is_decl = matches!(func.r#type, FunctionType::FunctionDeclaration);
        if is_decl {
            self.bun.note_ident(func.id.as_ref());
        }
        let saved = self.bun.enter_scope();
        if !is_decl {
            self.bun.note_ident(func.id.as_ref());
        }
        self.bun.note_params(&func.params);
        walk::walk_function(self, func, flags);
        self.bun.leave_scope(saved);
    }

    pub(super) fn visit_bun_arrow(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let saved = self.bun.enter_scope();
        self.bun.note_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.bun.leave_scope(saved);
    }

    pub(super) fn visit_bun_catch(&mut self, clause: &CatchClause<'a>) {
        let saved = self.bun.enter_scope();
        if let Some(param) = &clause.param {
            self.bun.note_pattern(&param.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.bun.leave_scope(saved);
    }
}
