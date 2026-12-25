use super::{select, ScopeVisitor, Snapshot};
use crate::embedded::walk::transaction_flow::exits;
use oxc_ast::ast::{BreakStatement, ContinueStatement, Statement};
use oxc_ast_visit::Visit;

/// Only a branch whose sole statement throws is unreachable at the join.
/// The walk still visits its expression; try/catch invalidates the joined facts.
pub(super) fn throws(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => {
            matches!(block.body.as_slice(), [Statement::ThrowStatement(_)])
        }
        _ => false,
    }
}

/// Whether the code after `statement` never runs for a `given` text. A `break`
/// counts when `ends_loop`: one in a `switch` only leaves that.
pub(in crate::embedded::walk::variants) fn leaves_given(
    statement: &Statement<'_>,
    ends_loop: bool,
) -> bool {
    let leaves = |statement: &Statement<'_>| leaves_given(statement, ends_loop);
    match statement {
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::ContinueStatement(_) => true,
        Statement::BreakStatement(statement) => ends_loop && statement.label.is_none(),
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        Statement::IfStatement(statement) => {
            leaves(&statement.consequent) && statement.alternate.as_ref().is_some_and(leaves)
        }
        _ => false,
    }
}

pub(in crate::embedded::walk) fn block_leaves_given(
    block: &oxc_ast::ast::BlockStatement<'_>,
    ends_loop: bool,
) -> bool {
    block
        .body
        .last()
        .is_some_and(|statement| leaves_given(statement, ends_loop))
}

/// A branch that always leaves the function. A `break` or `continue` inside
/// it reaches other code of the function with what the branch did.
pub(super) fn leaves(statement: &Statement<'_>) -> bool {
    let mut jumps = Jumps(false);
    exits(statement) && {
        jumps.visit_statement(statement);
        !jumps.0
    }
}

struct Jumps(bool);

impl<'a> Visit<'a> for Jumps {
    fn visit_break_statement(&mut self, _: &BreakStatement<'a>) {
        self.0 = true;
    }

    fn visit_continue_statement(&mut self, _: &ContinueStatement<'a>) {
        self.0 = true;
    }
}

/// Continues with the branch that did not leave. Bindings of an enclosing
/// function outlive this one, so for those both branches count.
pub(super) fn resume(
    visitor: &mut ScopeVisitor<'_>,
    (left, right): (&Snapshot, &Snapshot),
    left_stays: bool,
    id: u64,
    arms: (u32, u32),
) {
    let (stays, left_out) = if left_stays {
        (left, right)
    } else {
        (right, left)
    };
    select(visitor, stays, left_out);
    let owner = visitor.function_scopes.last().copied().unwrap_or(0);
    visitor.join_scopes(left, right, id, arms, owner);
}
