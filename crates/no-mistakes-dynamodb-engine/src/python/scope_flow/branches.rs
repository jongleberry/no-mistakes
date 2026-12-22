use super::{
    hide_pattern, is_irrefutable_pattern, merge_into, merge_scopes, record_if_active, LoopExits,
    ScopeBinding,
};
use ruff_python_ast::{ExceptHandler, Expr, Stmt, StmtIf, StmtMatch, StmtTry, StmtWhile};
use std::collections::BTreeMap;
type Scope<B> = BTreeMap<String, B>;

/// Block results say whether any path reaches the next statement.
pub trait Flow<B: ScopeBinding, T: Copy> {
    fn block(&mut self, body: &[Stmt], scope: &mut Scope<B>, ctx: T) -> bool;
    fn test(&mut self, expr: &Expr, scope: &mut Scope<B>, ctx: T);
    fn guard_effect(&self, expr: &Expr, scope: &mut Scope<B>);
    fn exceptions(&mut self) -> &mut Option<Scope<B>>;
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

    fn visit_try(&mut self, node: &StmtTry, scope: &mut Scope<B>, ctx: T) -> bool {
        let outer = self.exceptions().replace(scope.clone());
        let pending = self.loops().take();
        *self.loops() = pending.as_ref().map(|_| LoopExits::default());
        let live = self.block(&node.body, scope, ctx);
        let entry = self.exceptions().clone().unwrap_or_default();
        let mut paths = Vec::new();
        if live && self.block(&node.orelse, scope, ctx) {
            paths.push(scope.clone());
        }
        for handler in &node.handlers {
            let ExceptHandler::ExceptHandler(h) = handler;
            let mut inner = entry.clone();
            if let Some(ty) = &h.type_ {
                self.test(ty, &mut inner, ctx);
            }
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            if self.block(&h.body, &mut inner, ctx) {
                if let Some(name) = &h.name {
                    inner.remove(name.as_str());
                }
                paths.push(inner);
            }
        }
        let mut all = std::mem::replace(self.exceptions(), outer).unwrap_or_default();
        record_if_active(self.exceptions(), &all);
        let mut exits = std::mem::replace(self.loops(), pending).unwrap_or_default();
        let mut normal = (!paths.is_empty()).then(|| merge_scopes(&paths));
        if !node.finalbody.is_empty() {
            // Inspect calls once with exceptional and returning paths included.
            // Transfer final assignments separately to each continuing destination.
            if !self.block(&node.finalbody, &mut all, ctx) {
                return false;
            }
            let prev = std::mem::replace(self.collecting(), true);
            let saved = self.loops().take();
            for path in [&mut normal, &mut exits.broken, &mut exits.continued]
                .into_iter()
                .flatten()
            {
                self.block(&node.finalbody, path, ctx);
            }
            *self.loops() = saved;
            *self.collecting() = prev;
        }
        if let Some(parent) = self.loops() {
            if let Some(path) = exits.broken {
                parent.record_break(&path);
            }
            if let Some(path) = exits.continued {
                parent.record_continue(&path);
            }
        }
        if let Some(path) = normal {
            *scope = path;
            true
        } else {
            false
        }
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
