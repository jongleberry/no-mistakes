use super::{shared, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, FunctionBody, ObjectExpression, Statement, VariableDeclarationKind,
};
use std::collections::BTreeMap;

pub(super) struct Scope<'a, 'b, 'c> {
    pub(super) ctx: &'b Ctx<'a, 'c>,
    locals: BTreeMap<&'a str, &'a Expression<'a>>,
    pub(super) config_param: Option<&'a str>,
}

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(super) fn top(ctx: &'b Ctx<'a, 'c>) -> Self {
        Self::top_with_param(ctx, None)
    }

    pub(super) fn top_with_param(ctx: &'b Ctx<'a, 'c>, config_param: Option<&'a str>) -> Self {
        Self {
            ctx,
            locals: BTreeMap::new(),
            config_param,
        }
    }

    pub(super) fn from_body(
        ctx: &'b Ctx<'a, 'c>,
        body: &'a FunctionBody<'a>,
        config_param: Option<&'a str>,
    ) -> Self {
        let mut locals = BTreeMap::new();
        for stmt in &body.statements {
            let Statement::VariableDeclaration(decl) = stmt else {
                continue;
            };
            if decl.kind != VariableDeclarationKind::Const {
                continue;
            }
            for declarator in &decl.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&declarator.id, declarator.init.as_ref())
                {
                    locals.insert(id.name.as_str(), init);
                }
            }
        }
        Self {
            ctx,
            locals,
            config_param,
        }
    }

    pub(super) fn is_local(&self, name: &str) -> bool {
        self.locals.contains_key(name) || self.config_param == Some(name)
    }

    pub(super) fn resolve_ident(&self, name: &str) -> Option<&'a Expression<'a>> {
        if let Some(expr) = self.locals.get(name) {
            return Some(*expr);
        }
        (!self.ctx.reassigned.contains(name))
            .then(|| self.ctx.bindings.get(name).copied())
            .flatten()
    }

    pub(super) fn resolve_expr(&self, mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
        for _ in 0..MAX_DEPTH {
            let inner = unwrap_ts_wrappers(expr);
            let Expression::Identifier(id) = inner else {
                return inner;
            };
            let Some(next) = self.resolve_ident(id.name.as_str()) else {
                return inner;
            };
            expr = next;
        }
        unwrap_ts_wrappers(expr)
    }

    pub(super) fn property(
        &self,
        object: &'a ObjectExpression<'a>,
        key: &str,
    ) -> Option<&'a Expression<'a>> {
        let value = shared::property_expression_deep(object, key, &self.ctx.bindings)?;
        Some(self.resolve_expr(value))
    }
}
