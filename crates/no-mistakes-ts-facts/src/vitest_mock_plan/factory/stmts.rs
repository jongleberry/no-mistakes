use super::Ctx;
use oxc_ast::ast::{BindingPattern, FunctionBody, Statement, VariableDeclarationKind};

impl Ctx<'_, '_, '_> {
    pub(super) fn factory_body(&mut self, body: &FunctionBody<'_>) -> bool {
        let Some((last, rest)) = body.statements.split_last() else {
            return false;
        };
        rest.iter().all(|s| self.factory_stmt(s))
            && matches!(last, Statement::ReturnStatement(returned)
                if returned.argument.as_ref().is_some_and(|e| self.expr(e)))
    }

    fn factory_stmt(&mut self, stmt: &Statement<'_>) -> bool {
        match stmt {
            Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Const => {
                decl.declarations.iter().all(|d| {
                    self.pattern_isolated(&d.id) && d.init.as_ref().is_some_and(|e| self.expr(e))
                })
            }
            Statement::FunctionDeclaration(f) if !f.generator => {
                self.fn_params_isolated(&f.params)
                    && f.body.as_deref().is_some_and(|b| self.nested_fn_body(b))
            }
            _ => false,
        }
    }

    pub(super) fn nested_fn_body(&mut self, body: &FunctionBody<'_>) -> bool {
        let prev = self.allow_writes_in_fn;
        self.allow_writes_in_fn = true;
        let ok = body.statements.iter().all(|s| self.stmt(s));
        self.allow_writes_in_fn = prev;
        ok
    }

    fn stmt(&mut self, stmt: &Statement<'_>) -> bool {
        match stmt {
            Statement::EmptyStatement(_)
            | Statement::BreakStatement(_)
            | Statement::ContinueStatement(_) => true,
            Statement::BlockStatement(b) => b.body.iter().all(|s| self.stmt(s)),
            Statement::ExpressionStatement(s) => self.expr(&s.expression),
            Statement::ReturnStatement(s) => s.argument.as_ref().is_none_or(|e| self.expr(e)),
            Statement::ThrowStatement(s) => self.expr(&s.argument),
            Statement::IfStatement(s) => {
                self.expr(&s.test)
                    && self.stmt(&s.consequent)
                    && s.alternate.as_ref().is_none_or(|a| self.stmt(a))
            }
            Statement::VariableDeclaration(decl) => decl.declarations.iter().all(|d| {
                self.pattern_isolated(&d.id) && d.init.as_ref().is_none_or(|e| self.expr(e))
            }),
            Statement::FunctionDeclaration(f) if !f.generator => {
                self.fn_params_isolated(&f.params)
                    && f.body.as_deref().is_none_or(|b| self.nested_fn_body(b))
            }
            Statement::TryStatement(t) => {
                t.block.body.iter().all(|s| self.stmt(s))
                    && t.handler.as_ref().is_none_or(|h| {
                        h.param
                            .as_ref()
                            .is_none_or(|p| self.pattern_isolated(&p.pattern))
                            && h.body.body.iter().all(|s| self.stmt(s))
                    })
                    && t.finalizer
                        .as_ref()
                        .is_none_or(|f| f.body.iter().all(|s| self.stmt(s)))
            }
            _ => false,
        }
    }

    fn fn_params_isolated(&mut self, params: &oxc_ast::ast::FormalParameters<'_>) -> bool {
        params
            .items
            .iter()
            .all(|p| self.pattern_isolated(&p.pattern))
            && params
                .rest
                .as_ref()
                .is_none_or(|r| self.pattern_isolated(&r.rest.argument))
    }

    pub(super) fn pattern_isolated(&mut self, pat: &BindingPattern<'_>) -> bool {
        match pat {
            BindingPattern::BindingIdentifier(_) => true,
            BindingPattern::ObjectPattern(obj) => {
                obj.properties
                    .iter()
                    .all(|p| !p.key.is_computed() && self.pattern_isolated(&p.value))
                    && obj
                        .rest
                        .as_ref()
                        .is_none_or(|r| self.pattern_isolated(&r.argument))
            }
            BindingPattern::ArrayPattern(arr) => {
                arr.elements.iter().all(|e| {
                    e.as_binding_pattern()
                        .is_none_or(|p| self.pattern_isolated(p))
                }) && arr
                    .rest
                    .as_ref()
                    .is_none_or(|r| self.pattern_isolated(&r.argument))
            }
            BindingPattern::AssignmentPattern(assign) => {
                self.pattern_isolated(&assign.left) && self.expr(&assign.right)
            }
        }
    }
}
