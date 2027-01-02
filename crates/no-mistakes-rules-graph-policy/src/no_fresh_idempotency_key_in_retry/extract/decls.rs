//! Variable-declarator and default-export extraction helpers.

use super::super::facts::{FnId, LocalBinding, SymId};
use super::body::ExtractCtx;
use super::callee::{is_reassigned, resolve_target, unwrap_expr};
use oxc_ast::ast::{
    BindingPattern, ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression,
    VariableDeclarator,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn extract_export_default(
        &mut self,
        fn_id: FnId,
        default: &ExportDefaultDeclaration<'_>,
    ) {
        match &default.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                let name = func.id.as_ref().map_or("default", |id| id.name.as_str());
                let child = self.extract_fn_expr(fn_id, func, Some(name.to_owned()));
                if fn_id == 0 {
                    self.facts.module_fns.insert(name.to_owned(), child);
                }
            }
            other => {
                let Some(expr) = other.as_expression() else {
                    return;
                };
                match unwrap_expr(expr) {
                    Expression::ArrowFunctionExpression(arrow) => {
                        let child = self.extract_arrow(fn_id, arrow, Some("default".into()));
                        if fn_id == 0 {
                            self.facts.module_fns.insert("default".into(), child);
                        }
                    }
                    Expression::FunctionExpression(func) => {
                        let child = self.extract_fn_expr(fn_id, func, Some("default".into()));
                        if fn_id == 0 {
                            self.facts.module_fns.insert("default".into(), child);
                        }
                    }
                    _ => {
                        if let Some(target) =
                            resolve_target(expr, self.facts, self.scoping, self.local_aliases)
                        {
                            self.facts.module_aliases.insert("default".into(), target);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn extract_declarator(
        &mut self,
        fn_id: FnId,
        is_const: bool,
        decl: &VariableDeclarator<'_>,
    ) {
        match &decl.id {
            BindingPattern::BindingIdentifier(id) => {
                let sym = id.symbol_id();
                let sym_id = sym.index() as SymId;
                let reassigned = is_reassigned(self.scoping, sym);
                let Some(init) = &decl.init else {
                    if !reassigned {
                        self.record_receiver(sym_id, decl.type_annotation.as_deref(), None);
                    }
                    self.facts.functions[fn_id]
                        .locals
                        .insert(sym_id, LocalBinding::Uninitialized);
                    return;
                };

                if !reassigned {
                    if matches!(unwrap_expr(init), Expression::CallExpression(_)) {
                        self.facts.call_results.insert(sym_id);
                    }
                    self.record_receiver(sym_id, decl.type_annotation.as_deref(), Some(init));
                }
                self.mark_mutated_expr(init);
                if is_const && !reassigned {
                    if fn_id == 0
                        && self.scoping.symbol_scope_id(sym) == self.scoping.root_scope_id()
                    {
                        if let Expression::CallExpression(call) = unwrap_expr(init) {
                            let targets = call
                                .arguments
                                .iter()
                                .filter_map(|arg| {
                                    resolve_target(
                                        arg.as_expression()?,
                                        self.facts,
                                        self.scoping,
                                        self.local_aliases,
                                    )
                                })
                                .collect();
                            self.facts.wrapped.insert(id.name.to_string(), targets);
                        }
                    }
                    if let Some(target) =
                        resolve_target(init, self.facts, self.scoping, self.local_aliases)
                    {
                        if fn_id == 0
                            && self.scoping.symbol_scope_id(sym) == self.scoping.root_scope_id()
                        {
                            self.facts
                                .module_aliases
                                .insert(id.name.to_string(), target.clone());
                        }
                        self.local_aliases.insert(sym_id, target);
                    }
                }
                let child = match unwrap_expr(init) {
                    Expression::ArrowFunctionExpression(arrow) => {
                        self.extract_arrow(fn_id, arrow, Some(id.name.to_string()))
                    }
                    Expression::FunctionExpression(func) => {
                        self.extract_fn_expr(fn_id, func, Some(id.name.to_string()))
                    }
                    _ => {
                        let expr = self.expr_fact(fn_id, init);
                        self.facts.functions[fn_id].locals.insert(
                            sym_id,
                            LocalBinding::Expr {
                                expr,
                                offset: decl.span.end,
                            },
                        );

                        return;
                    }
                };
                if !reassigned {
                    self.facts.local_fns.insert(sym_id, child);
                    self.facts.functions[fn_id]
                        .locals
                        .insert(sym_id, LocalBinding::Fn(child));
                    if self.scoping.symbol_scope_id(sym) == self.scoping.root_scope_id() {
                        self.facts.module_fns.insert(id.name.to_string(), child);
                    }
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                let Some(init) = &decl.init else { return };
                self.mark_mutated_expr(init);
                if is_const {
                    if let Some(base) =
                        resolve_target(init, self.facts, self.scoping, self.local_aliases)
                    {
                        for prop in &obj.properties {
                            let (BindingPattern::BindingIdentifier(ident), Some(key)) = (
                                &prop.value,
                                prop.key
                                    .static_name()
                                    .and_then(|name| name.as_str().map(str::to_owned)),
                            ) else {
                                continue;
                            };
                            if !is_reassigned(self.scoping, ident.symbol_id()) {
                                let target = super::module::append_member(base.clone(), &[key]);
                                if fn_id == 0
                                    && self.scoping.symbol_scope_id(ident.symbol_id())
                                        == self.scoping.root_scope_id()
                                {
                                    self.facts
                                        .module_aliases
                                        .insert(ident.name.to_string(), target.clone());
                                }
                                self.local_aliases
                                    .insert(ident.symbol_id().index() as SymId, target);
                            }
                        }
                    }
                }
                self.record_pattern(fn_id, decl, init);
            }
            _ => {
                if let Some(init) = &decl.init {
                    self.mark_mutated_expr(init);
                    self.record_pattern(fn_id, decl, init);
                }
            }
        }
    }
}
