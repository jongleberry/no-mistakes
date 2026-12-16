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

fn test_expression<'a>(stmt: &'a Statement<'a>) -> Option<&'a Expression<'a>> {
    match stmt {
        Statement::WhileStatement(stmt) => Some(&stmt.test),
        Statement::ForStatement(stmt) => stmt.test.as_ref(),
        _ => None,
    }
}

fn iterated_expression<'a>(stmt: &'a Statement<'a>) -> Option<&'a Expression<'a>> {
    match stmt {
        Statement::ForInStatement(stmt) => Some(&stmt.right),
        Statement::ForOfStatement(stmt) => Some(&stmt.right),
        _ => None,
    }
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
    ) -> Vec<Hold> {
        if let Some(decl) = initializer(stmt) {
            self.declaration(active, decl, exits);
        }
        let mut end = body_start;
        if let Statement::ForStatement(stmt) = stmt {
            if let Some(init) = stmt.init.as_ref().and_then(ForStatementInit::as_expression) {
                self.ordered_expression(init, active, exits);
            }
            if let Some(update) = &stmt.update {
                end = update.span().start;
            }
        }
        let mut skipped = None;
        if let Some(test) = test_expression(stmt) {
            if self.false_skips_assignment(test) {
                skipped = Some(active.clone());
            }
            self.ordered_expression(test, active, exits);
        }
        if let Some(right) = iterated_expression(stmt) {
            self.ordered_expression(right, active, exits);
        }
        self.cover_until(active, end);
        let body = super::clone_at(active, body_start);
        if let Some(before) = skipped {
            *active = reset_at(before, end);
        }
        body
    }

    // Assignments append new checkouts, releases retain the remaining order.
    // Only the surviving prefix belongs to the previous iteration, even when
    // a replacement comes from exactly the same connect expression.
    pub(super) fn cross_header(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) {
        let end = stmt.span().end;
        let mut carried = active.len();
        let mut start = stmt.span().start;
        if let Statement::ForStatement(loop_stmt) = stmt {
            start = loop_stmt.body.span().start;
            for expr in loop_stmt.update.iter().chain(&loop_stmt.test) {
                *active = reset_at(std::mem::take(active), expr.span().start);
                self.header_part(expr, active, exits, end, &mut carried);
            }
        } else if let Statement::WhileStatement(loop_stmt) = stmt {
            start = loop_stmt.body.span().start;
            let test = &loop_stmt.test;
            *active = reset_at(std::mem::take(active), test.span().start);
            self.header_part(test, active, exits, end, &mut carried);
        }
        for hold in &active[..carried] {
            self.back_edges
                .entry((end, hold.connect_call_start))
                .or_default()
                .body_start = Some(start);
        }
    }

    fn header_part(
        &mut self,
        expr: &Expression<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        end: u32,
        carried: &mut usize,
    ) {
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::SequenceExpression(seq) = expr {
            for item in &seq.expressions {
                self.header_part(item, active, exits, end, carried);
            }
            return;
        }
        let span = expr.span();
        let release = super::super::extract_held_client_release::release_call(expr);
        for hold in &active[..*carried] {
            let mut until = span.end;
            if let Some((_, _, at)) =
                release.filter(|(name, _, _)| hold.names.iter().any(|alias| alias == name))
            {
                until = at;
                *carried -= 1;
            }
            self.back_edges
                .entry((end, hold.connect_call_start))
                .or_default()
                .header
                .push(span.start..until);
        }
        self.ordered_expression(expr, active, exits);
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

include!("extract_held_client_ordered_expression.rs");

include!("extract_held_client_loop_test.rs");
