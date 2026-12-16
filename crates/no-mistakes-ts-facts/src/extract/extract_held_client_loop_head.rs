use super::super::extract_held_client_binding::invalidate_expression_writes;
use super::super::extract_held_client_release::release_expression;
use super::{reset_at, Exit, Exits, Flow, Hold};
use crate::extract::assignment_target_names;
use crate::extract::extract_held_client_flow::lexical_names;
use oxc_ast::ast::{
    Expression, ForStatementInit, ForStatementLeft, Statement, VariableDeclaration,
};
use oxc_span::GetSpan;

fn initializer<'a>(stmt: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    let Statement::ForStatement(stmt) = stmt else {
        return None;
    };
    match &stmt.init {
        Some(ForStatementInit::VariableDeclaration(decl)) => Some(decl),
        _ => None,
    }
}

fn target<'a>(stmt: &'a Statement<'a>) -> Option<&'a ForStatementLeft<'a>> {
    match stmt {
        Statement::ForOfStatement(stmt) => Some(&stmt.left),
        Statement::ForInStatement(stmt) => Some(&stmt.left),
        _ => None,
    }
}

pub(in crate::extract) fn names<'a>(stmt: &'a Statement<'a>) -> Vec<&'a str> {
    let decl = match target(stmt) {
        Some(ForStatementLeft::VariableDeclaration(decl)) => Some(decl.as_ref()),
        _ => initializer(stmt),
    };
    decl.into_iter().flat_map(lexical_names).collect()
}

fn expression_may_throw(expr: &Expression<'_>) -> bool {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    !expr.is_literal()
}

impl Flow<'_> {
    pub(super) fn initialize_loop(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        body_start: u32,
    ) {
        if let Some(decl) = initializer(stmt) {
            self.declaration(active, decl, exits);
        }
        if let Statement::ForOfStatement(iter) = stmt {
            self.loop_expression(&iter.right, active, exits);
        }
        let mut end = body_start;
        if let Statement::ForStatement(stmt) = stmt {
            if let Some(init) = stmt.init.as_ref().and_then(ForStatementInit::as_expression) {
                self.loop_expression(init, active, exits);
            }
            if let Some(test) = &stmt.test {
                self.loop_expression(test, active, exits);
            }
            if let Some(update) = &stmt.update {
                end = update.span().start;
            }
        }
        self.cover_until(active, end);
    }

    // The update is written before the body but runs only on fallthrough
    // or continue, with the bindings and checkouts left by that iteration.
    pub(super) fn loop_update(
        &mut self,
        stmt: &Statement<'_>,
        next: &mut Vec<Hold>,
        exits: &mut Exits,
    ) {
        let Statement::ForStatement(stmt) = stmt else {
            return;
        };
        if let Some(update) = &stmt.update {
            *next = reset_at(std::mem::take(next), update.span().start);
            self.loop_expression(update, next, exits);
        }
    }

    // A repeated classic-loop test runs after the update, even though its
    // source span precedes both the update and the body.
    pub(super) fn repeat_test(
        &mut self,
        stmt: &Statement<'_>,
        next: &mut Vec<Hold>,
        exits: &mut Exits,
    ) {
        let Statement::ForStatement(stmt) = stmt else {
            return;
        };
        if let Some(test) = &stmt.test {
            *next = reset_at(std::mem::take(next), test.span().start);
            self.loop_expression(test, next, exits);
        }
    }

    fn loop_expression(
        &mut self,
        expr: &Expression<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) {
        invalidate_expression_writes(&mut self.write_counts, active, expr);
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::SequenceExpression(seq) = expr {
            for item in &seq.expressions {
                self.loop_expression(item, active, exits);
            }
            return;
        }
        let release = release_expression(expr);
        let release_arguments_may_throw = release.is_some_and(|(_, may_throw)| may_throw);
        if self.track_throws
            && expression_may_throw(expr)
            && (release.is_none() || release_arguments_may_throw)
        {
            exits.add(Exit::Throw, active, expr.span().start);
        }
        let end = expr.span().end;
        let released = self.apply_release_expression(active, expr);
        self.cover_until(active, end);
        if !released {
            self.apply_assignment(active, expr, end);
        }
    }

    // Iteration writes happen only after the iterable yielded a value.
    pub(super) fn iteration_target(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        at: u32,
    ) {
        match target(stmt) {
            Some(ForStatementLeft::VariableDeclaration(decl)) => {
                for item in &decl.declarations {
                    for id in item.id.get_binding_identifiers() {
                        self.bind(active, id.name.as_str(), None, at);
                    }
                }
            }
            Some(left) => {
                for name in assignment_target_names(left.to_assignment_target()) {
                    self.bind(active, &name, None, at);
                }
            }
            None => {}
        }
    }
}
