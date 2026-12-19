use super::{string, unwrap_ts_wrappers};
use oxc_ast::ast::{BreakStatement, Expression, Statement, SwitchStatement};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

pub(super) fn switch_narrowing(statement: &SwitchStatement<'_>) -> Option<(String, Vec<String>)> {
    let Expression::Identifier(key) = unwrap_ts_wrappers(&statement.discriminant) else {
        return None;
    };
    // Work backwards so a fallthrough inherits the next body's outcome.
    let mut exits = false;
    let mut default_exits = false;
    let mut reachable = Vec::new();
    for case in statement.cases.iter().rev() {
        exits = statements_exit_without_break(&case.consequent, exits);
        if let Some(test) = &case.test {
            reachable.push((string(test)?, exits));
        } else {
            default_exits = exits;
        }
    }
    if !default_exits {
        return None;
    }
    // Duplicate labels enter at the first matching case only.
    let mut unique = BTreeSet::new();
    let mut literals = Vec::new();
    for (literal, exits) in reachable.into_iter().rev() {
        if unique.insert(literal.clone()) && !exits {
            literals.push(literal);
        }
    }
    Some((key.name.to_string(), literals))
}

fn statements_exit_without_break(statements: &[Statement<'_>], fallthrough_exits: bool) -> bool {
    for statement in statements {
        if may_break(statement) {
            return false;
        }
        if statement_exits_without_break(statement) {
            return true;
        }
    }
    fallthrough_exits
}

fn statement_exits_without_break(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::ContinueStatement(_) => true,
        Statement::BlockStatement(block) => statements_exit_without_break(&block.body, false),
        Statement::IfStatement(if_statement) => {
            statement_exits_without_break(&if_statement.consequent)
                && if_statement
                    .alternate
                    .as_ref()
                    .is_some_and(statement_exits_without_break)
        }
        _ => false,
    }
}

fn may_break(statement: &Statement<'_>) -> bool {
    struct Breaks(bool);
    impl<'a> Visit<'a> for Breaks {
        fn visit_break_statement(&mut self, statement: &BreakStatement<'a>) {
            self.0 = true;
            walk::walk_break_statement(self, statement);
        }
    }
    let mut breaks = Breaks(false);
    breaks.visit_statement(statement);
    breaks.0
}
