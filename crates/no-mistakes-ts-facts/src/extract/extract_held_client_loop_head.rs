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
            self.ordered_expression(&iter.right, active, exits);
        }
        let mut end = body_start;
        if let Statement::ForStatement(stmt) = stmt {
            if let Some(init) = stmt.init.as_ref().and_then(ForStatementInit::as_expression) {
                self.ordered_expression(init, active, exits);
            }
            if let Some(test) = &stmt.test {
                self.ordered_expression(test, active, exits);
            }
            if let Some(update) = &stmt.update {
                end = update.span().start;
            }
        }
        self.cover_until(active, end);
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

    pub(in crate::extract) fn ordered_expression<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> &'a Expression<'a> {
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::SequenceExpression(seq) = expr {
            // Each operand sees the state left by its predecessors. Only
            // the final value flows into a declaration binding.
            let mut value = expr;
            for item in &seq.expressions {
                value = self.ordered_expression(item, active, exits);
                self.forget_operand_writes(active, crate::syntax_helpers::unwrap_ts_wrappers(item));
            }
            return value;
        }
        invalidate_expression_writes(&mut self.write_counts, active, expr);
        let release = release_expression(expr);
        let known_release = release.is_some_and(|(name, may_throw)| {
            !may_throw
                && active
                    .iter()
                    .any(|hold| hold.names.iter().any(|alias| alias == name))
        });
        if self.track_throws && expression_may_throw(expr) && !known_release {
            exits.add(Exit::Throw, active, expr.span().start);
        }
        let end = expr.span().end;
        let released = self.apply_release_expression(active, expr);
        self.cover_until(active, end);
        if !released {
            self.apply_assignment(active, expr, end);
        }
        expr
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
