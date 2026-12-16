use super::{collect_awaited_calls, JoinScan};
use crate::extract::extract_held_client_release::{call_before_release, release_statement};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, Expression, ForOfStatement, FunctionBody,
    IfStatement, ReturnStatement, Statement, VariableDeclaration, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

// A different arm can reach the next poll with the same checkout. Only
// exclude an adjacent release when flow closed this checkout at that site.
fn note_releases(statements: &[Statement<'_>], releases: &mut FxHashSet<(u32, u32)>) {
    for pair in statements.windows(2) {
        let [Statement::VariableDeclaration(_), next] = pair else {
            continue;
        };
        if let Some((name, false)) = release_statement(next) {
            if let Some(at) = call_before_release(pair, name) {
                releases.insert((at, next.span().start));
            }
        }
    }
}

impl<'a> Visit<'a> for JoinScan {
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
        if decl.kind.is_const() {
            for item in &decl.declarations {
                if let Some(init) = &item.init {
                    collect_awaited_calls(init, self.promise_is_global, &mut self.produced);
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        // An async return adopts the saved promise or its chained result
        // even when the caller never writes an explicit await.
        if let Some(value) = &stmt.argument {
            let adopts = match value.get_inner_expression() {
                Expression::Identifier(_) => true,
                Expression::CallExpression(call) => {
                    call.callee.as_member_expression().is_some_and(|member| {
                        matches!(
                            member.static_property_name().and_then(|name| name.as_str()),
                            Some("then" | "catch" | "finally")
                        )
                    })
                }
                _ => false,
            };
            if adopts {
                self.suspensions.push(value.span().end - 1);
            }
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
