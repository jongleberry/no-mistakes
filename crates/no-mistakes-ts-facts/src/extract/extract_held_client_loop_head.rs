use super::{reset_at, Exit, Exits, Flow, Hold};
use crate::extract::extract_held_client_flow::lexical_names;
use crate::extract::{assignment_target_names, extract_held_client_release::assignment_expression};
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

pub(super) fn names<'a>(stmt: &'a Statement<'a>) -> Vec<&'a str> {
    let decl = match target(stmt) {
        Some(ForStatementLeft::VariableDeclaration(decl)) => Some(decl.as_ref()),
        _ => initializer(stmt),
    };
    decl.into_iter().flat_map(lexical_names).collect()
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
            self.declaration(active, decl);
        }
        let mut end = body_start;
        if let Statement::ForStatement(stmt) = stmt {
            if let Some(init) = stmt.init.as_ref().and_then(ForStatementInit::as_expression) {
                self.loop_expression(init, active);
            }
            if self.track_throws && stmt.test.is_some() {
                exits.add(Exit::Throw, active, stmt.span.start);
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
        if self.track_throws && (stmt.test.is_some() || stmt.update.is_some()) {
            exits.add(Exit::Throw, next, stmt.span.end);
        }
        if let Some(update) = &stmt.update {
            *next = reset_at(std::mem::take(next), update.span().start);
            self.loop_expression(update, next);
        }
    }

    fn loop_expression(&mut self, expr: &Expression<'_>, active: &mut Vec<Hold>) {
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::SequenceExpression(seq) = expr {
            for item in &seq.expressions {
                self.loop_expression(item, active);
            }
            return;
        }
        let end = expr.span().end;
        self.cover_until(active, end);
        if let Some((name, value)) = assignment_expression(expr) {
            self.bind(active, name, value, end);
        } else if let Expression::AssignmentExpression(assign) = expr {
            for name in assignment_target_names(&assign.left) {
                self.bind(active, &name, None, end);
            }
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
