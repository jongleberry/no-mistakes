use super::{
    hide_pattern, is_irrefutable_pattern, merge_into, merge_scopes, Exceptions, LoopExits,
    ScopeBinding,
};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Expr, Stmt, StmtIf, StmtMatch, StmtTry, StmtWhile};
use std::collections::BTreeMap;
type Scope<B> = BTreeMap<String, B>;

// __exit__ and __aexit__ may suppress an exception raised while evaluating
// an expression, even in a return or a loop that never breaks.
fn may_raise(body: &[Stmt]) -> bool {
    struct MayRaise(bool);
    impl<'ast> Visitor<'ast> for MayRaise {
        fn visit_expr(&mut self, expr: &'ast Expr) {
            self.0 |= !matches!(expr, Expr::Name(_)) && !expr.is_literal_expr();
        }
    }
    let mut visitor = MayRaise(false);
    visitor.visit_body(body);
    visitor.0
}

/// Block results say whether any path reaches the next statement.
pub trait Flow<B: ScopeBinding, T: Copy> {
    fn block(&mut self, body: &[Stmt], scope: &mut Scope<B>, ctx: T) -> bool;
    fn test(&mut self, expr: &Expr, scope: &mut Scope<B>, ctx: T);
    fn guard_effect(&self, expr: &Expr, scope: &mut Scope<B>);
    fn exceptions(&mut self) -> &mut Exceptions<B>;
    fn loops(&mut self) -> &mut Option<LoopExits<B>>;
    fn collecting(&mut self) -> &mut bool;

    fn visit_if(&mut self, node: &StmtIf, scope: &mut Scope<B>, ctx: T) -> bool {
        self.test(&node.test, scope, ctx);
        let mut paths = Vec::new();
        let mut branch = scope.clone();
        if self.block(&node.body, &mut branch, ctx) {
            paths.push(branch);
        }
        for clause in &node.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.test(test, scope, ctx);
            }
            let mut branch = scope.clone();
            if self.block(&clause.body, &mut branch, ctx) {
                paths.push(branch);
            }
        }
        if node
            .elif_else_clauses
            .last()
            .is_none_or(|c| c.test.is_some())
        {
            paths.push(scope.clone());
        }
        *scope = merge_scopes(&paths);
        !paths.is_empty()
    }

    fn visit_match(&mut self, node: &StmtMatch, scope: &mut Scope<B>, ctx: T) -> bool {
        self.test(&node.subject, scope, ctx);
        let mut paths = Vec::new();
        let mut exhaustive = false;
        for case in &node.cases {
            let mut branch = scope.clone();
            hide_pattern(&case.pattern, &mut branch);
            if let Some(guard) = &case.guard {
                self.test(guard, &mut branch, ctx);
                self.guard_effect(guard, scope);
            } else if is_irrefutable_pattern(&case.pattern) {
                exhaustive = true;
            }
            if self.block(&case.body, &mut branch, ctx) {
                paths.push(branch);
            }
        }
        if !exhaustive {
            paths.push(scope.clone());
        }
        *scope = merge_scopes(&paths);
        !paths.is_empty()
    }

    fn with_body(&mut self, body: &[Stmt], scope: &mut Scope<B>, ctx: T) -> bool {
        let frame = self.exceptions();
        let outer = frame.raised.take();
        let cleanup = frame.cleanup.replace(scope.clone());
        let nested = std::mem::replace(&mut frame.in_with, true);
        let live = self.block(body, scope, ctx);
        let frame = self.exceptions();
        frame.in_with = nested;
        let raised = std::mem::replace(&mut frame.raised, outer);
        // Collect all bound values just as for finally. Forward them to any
        // enclosing cleanup even when this manager cannot resume execution.
        if let Some(all) = std::mem::replace(&mut frame.cleanup, cleanup) {
            frame.record_bound(&all);
            if !live && may_raise(body) {
                *scope = all;
                return true;
            }
        }
        if let Some(path) = raised {
            *scope = if live {
                merge_scopes(&[std::mem::take(scope), path])
            } else {
                path
            };
            true
        } else {
            live
        }
    }

    fn visit_try(&mut self, node: &StmtTry, scope: &mut Scope<B>, ctx: T) -> bool {
        super::exceptions::visit_try(self, node, scope, ctx)
    }

    fn finish_while(
        &mut self,
        node: &StmtWhile,
        scope: &mut Scope<B>,
        body: Option<Scope<B>>,
        mut exits: LoopExits<B>,
        ctx: T,
    ) -> bool {
        if !matches!(node.test.as_ref(), Expr::BooleanLiteral(b) if b.value) {
            let normal = super::loop_else_entry(scope, body, &exits, false);
            return self.finish_loop(scope, normal, exits, &node.orelse, ctx);
        }
        // A break can read a binding established on an earlier iteration.
        // Transfer the back edge through the body without reporting calls twice.
        if exits.broken.is_some() {
            if let Some(mut next) = super::loop_else_entry(scope, body, &exits, true) {
                let outer = self.loops().replace(exits);
                let prev = std::mem::replace(self.collecting(), true);
                self.block(&node.body, &mut next, ctx);
                *self.collecting() = prev;
                exits = std::mem::replace(self.loops(), outer).unwrap_or_default();
            }
        }
        self.finish_loop(scope, None, exits, &[], ctx)
    }

    fn finish_loop(
        &mut self,
        scope: &mut Scope<B>,
        mut normal: Option<Scope<B>>,
        exits: LoopExits<B>,
        orelse: &[Stmt],
        ctx: T,
    ) -> bool {
        if let Some(path) = &mut normal {
            if !self.block(orelse, path, ctx) {
                normal = None;
            }
        }
        if let Some(broken) = exits.broken {
            merge_into(&mut normal, &broken);
        }
        if let Some(path) = normal {
            *scope = path;
            true
        } else {
            false
        }
    }
}
