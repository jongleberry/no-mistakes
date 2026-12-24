use super::JoinScan;
use crate::extract::extract_held_client_release::release_statement;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, BindingIdentifier, ForOfStatement, FunctionBody,
    IfStatement, ReturnStatement, Statement, VariableDeclaration, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

// A simple literal binding cannot suspend, throw or change the client.
fn inert(stmt: &Statement<'_>) -> bool {
    let Statement::VariableDeclaration(decl) = stmt else {
        return false;
    };
    decl.kind.is_const()
        && decl.declarations.iter().all(|item| {
            item.id.get_binding_identifier().is_some()
                && item.init.as_ref().is_some_and(|init| init.is_literal())
        })
}

fn saved_call(stmt: &Statement<'_>) -> Option<u32> {
    let Statement::VariableDeclaration(decl) = stmt else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    item.id.get_binding_identifier()?;
    let oxc_ast::ast::Expression::CallExpression(call) =
        crate::syntax_helpers::unwrap_ts_wrappers(item.init.as_ref()?)
    else {
        return None;
    };
    Some(call.span.start)
}

// A different arm can reach the next poll with the same checkout. Only
// exclude a release when flow closed this checkout at that site.
fn note_releases(statements: &[Statement<'_>], releases: &mut FxHashSet<(u32, u32)>) {
    let mut previous = None;
    for stmt in statements.iter().filter(|stmt| !inert(stmt)) {
        if let (Some(at), Some((_, false))) = (previous, release_statement(stmt)) {
            releases.insert((at, stmt.span().start));
        }
        previous = saved_call(stmt);
    }
}

impl<'a> Visit<'a> for JoinScan<'a> {
    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.returns.enter();
    }

    fn leave_scope(&mut self) {
        self.returns.leave();
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        self.returns.shadow(id.name.as_str());
    }

    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        note_releases(&block.body, &mut self.releases);
        walk::walk_block_statement(self, block);
    }

    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        if stmt.is_iteration_statement() {
            // The initializer or iterable runs only once. A for-await
            // iterator, however, suspends again on each request for a value.
            let mut repeated = stmt.span();
            match stmt {
                Statement::ForOfStatement(stmt) => repeated.start = stmt.right.span().end,
                Statement::ForInStatement(stmt) => repeated.start = stmt.right.span().end,
                Statement::ForStatement(stmt) => {
                    if let Some(init) = &stmt.init {
                        repeated.start = init.span().end;
                    }
                }
                _ => {}
            }
            self.loops.push(repeated);
        }
        walk::walk_statement(self, stmt);
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        // Different iterations may take different arms before release.
        if let Some(other) = stmt.alternate.as_ref().filter(|_| {
            !self
                .loops
                .iter()
                .any(|span| span.contains_inclusive(stmt.span))
        }) {
            self.branches.push((stmt.consequent.span(), other.span()));
        }
        walk::walk_if_statement(self, stmt);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        walk::walk_variable_declaration(self, decl);
        if decl.kind.is_const() {
            for item in &decl.declarations {
                self.uses.candidate(item, self.promise_is_global);
                self.returns
                    .save(item, self.promise_is_global, &mut self.produced);
            }
        }
    }

    fn visit_try_statement(&mut self, stmt: &oxc_ast::ast::TryStatement<'a>) {
        if let Some(finalizer) = &stmt.finalizer {
            self.finalizers.push(finalizer.span);
            walk::walk_try_statement(self, stmt);
            self.finalizers.pop();
        } else {
            walk::walk_try_statement(self, stmt);
        }
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        if let Some(value) = &stmt.argument {
            // The outermost pending finally runs last. A return inside a
            // finalizer does not run that same finalizer again.
            let end = self
                .finalizers
                .iter()
                .find(|block| stmt.span.start < block.start)
                .map_or(value.span().end, |block| block.end);
            self.returns
                .record(value, self.promise_is_global, end - 1, &mut self.produced);
        }
        walk::walk_return_statement(self, stmt);
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'a>) {
        // Wrappers can extend past the start of the new checkout.
        self.suspensions
            .push(expr.argument.get_inner_expression().span().end - 1);
        walk::walk_await_expression(self, expr);
    }

    fn visit_yield_expression(&mut self, expr: &YieldExpression<'a>) {
        self.suspensions.push(expr.span.end - 1);
        walk::walk_yield_expression(self, expr);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if stmt.r#await {
            self.suspensions.push(stmt.right.span().end);
        }
        walk::walk_for_of_statement(self, stmt);
    }
}
