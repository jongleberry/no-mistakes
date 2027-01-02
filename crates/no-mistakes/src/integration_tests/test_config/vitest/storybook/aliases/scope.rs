use super::{shared, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, FormalParameters, FunctionBody, ObjectExpression, Statement,
    VariableDeclarationKind,
};
use std::collections::{BTreeMap, BTreeSet};

mod visitors;

pub(super) struct Scope<'a, 'b, 'c> {
    pub(super) ctx: &'b Ctx<'a, 'c>,
    locals: BTreeMap<&'a str, &'a Expression<'a>>,
    shadowed: BTreeSet<String>,
    pub(super) config_param: Option<&'a str>,
}

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(super) fn top(ctx: &'b Ctx<'a, 'c>) -> Self {
        Self {
            ctx,
            locals: BTreeMap::new(),
            shadowed: BTreeSet::new(),
            config_param: None,
        }
    }

    pub(super) fn from_params(
        ctx: &'b Ctx<'a, 'c>,
        params: &'a FormalParameters<'a>,
        config_param: Option<&'a str>,
    ) -> Self {
        let mut scope = Self::top(ctx).child_from_params(params);
        scope.config_param = config_param;
        scope
    }

    pub(super) fn from_body(
        ctx: &'b Ctx<'a, 'c>,
        body: &'a FunctionBody<'a>,
        params: &'a FormalParameters<'a>,
        fn_name: Option<&'a str>,
        config_param: Option<&'a str>,
    ) -> Self {
        let mut scope = Self::top(ctx).child_from_body(body, params, fn_name);
        scope.config_param = config_param;
        scope
    }

    pub(super) fn child_from_params(&self, params: &'a FormalParameters<'a>) -> Self {
        let mut scope = Self {
            ctx: self.ctx,
            locals: self.locals.clone(),
            shadowed: self.shadowed.clone(),
            config_param: self.config_param,
        };
        for param in &params.items {
            scope.shadow_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            scope.shadow_pattern(&rest.rest.argument);
        }
        scope.config_param = scope.config_param.filter(|n| !scope.shadowed.contains(*n));
        scope
    }

    pub(super) fn child_from_body(
        &self,
        body: &'a FunctionBody<'a>,
        params: &'a FormalParameters<'a>,
        fn_name: Option<&'a str>,
    ) -> Self {
        let mut scope = self.child_from_params(params);
        if let Some(name) = fn_name {
            scope.locals.remove(name);
            scope.shadowed.insert(name.to_owned());
        }
        scope.extend_from_body(body);
        scope.config_param = scope.config_param.filter(|n| !scope.shadowed.contains(*n));
        scope
    }

    fn shadow_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in shared::binding_pattern_names(pattern) {
            self.locals.remove(name.as_str());
            self.shadowed.insert(name);
        }
    }

    fn extend_from_body(&mut self, body: &'a FunctionBody<'a>) {
        for stmt in &body.statements {
            match stmt {
                Statement::VariableDeclaration(decl) => {
                    for declarator in &decl.declarations {
                        self.shadow_pattern(&declarator.id);
                        if decl.kind == VariableDeclarationKind::Const {
                            if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                                (&declarator.id, declarator.init.as_ref())
                            {
                                self.locals.insert(id.name.as_str(), init);
                            }
                        }
                    }
                }
                Statement::FunctionDeclaration(func) => {
                    if let Some(id) = &func.id {
                        self.locals.remove(id.name.as_str());
                        self.shadowed.insert(id.name.to_string());
                    }
                }
                _ => {}
            }
        }
        for name in visitors::hoisted_vars(body) {
            self.locals.remove(name.as_str());
            self.shadowed.insert(name);
        }
    }

    pub(super) fn is_local(&self, name: &str) -> bool {
        self.shadowed.contains(name)
    }

    pub(super) fn resolve_local(&self, name: &str) -> Option<&'a Expression<'a>> {
        self.locals.get(name).copied()
    }

    pub(super) fn resolve_top(&self, name: &str) -> Option<&'a Expression<'a>> {
        (!self.ctx.reassigned.contains(name))
            .then(|| self.ctx.bindings.get(name).copied())
            .flatten()
    }

    pub(super) fn resolve_ident(&self, name: &str) -> Option<&'a Expression<'a>> {
        self.resolve_local(name).or_else(|| {
            (!self.is_local(name))
                .then(|| self.resolve_top(name))
                .flatten()
        })
    }

    pub(super) fn resolve_expr_scoped(
        &self,
        mut expr: &'a Expression<'a>,
    ) -> (&'a Expression<'a>, bool) {
        let mut in_local = true;
        for _ in 0..MAX_DEPTH {
            let inner = unwrap_ts_wrappers(expr);
            let Expression::Identifier(id) = inner else {
                return (inner, in_local);
            };
            let name = id.name.as_str();
            if in_local {
                if let Some(local) = self.resolve_local(name) {
                    expr = local;
                    continue;
                }
                if self.is_local(name) {
                    return (inner, true);
                }
                in_local = false;
            }
            let Some(next) = self.resolve_top(name) else {
                return (inner, in_local);
            };
            expr = next;
        }
        (unwrap_ts_wrappers(expr), in_local)
    }

    pub(super) fn resolve_expr(&self, expr: &'a Expression<'a>) -> &'a Expression<'a> {
        self.resolve_expr_scoped(expr).0
    }

    pub(super) fn uses_shadowed_name(&self, expr: &Expression<'_>) -> bool {
        visitors::uses_shadowed(expr, &self.shadowed)
    }

    pub(super) fn property(
        &self,
        object: &'a ObjectExpression<'a>,
        key: &str,
    ) -> Option<&'a Expression<'a>> {
        let mut bindings = self.ctx.bindings.clone();
        bindings.retain(|n, _| !self.ctx.reassigned.contains(n) && !self.shadowed.contains(n));
        for (&n, &e) in &self.locals {
            bindings.insert(n.to_owned(), e);
        }
        Some(self.resolve_expr(shared::property_expression_deep(object, key, &bindings)?))
    }
}
