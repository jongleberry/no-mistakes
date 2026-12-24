use oxc_ast::ast::Statement;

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

/// Whether the code after `statement` never runs. A `break` counts when
/// `ends_loop`: one in a `switch` only leaves that.
pub(in crate::embedded::walk::variants) fn leaves(
    statement: &Statement<'_>,
    ends_loop: bool,
) -> bool {
    let leaves = |statement: &Statement<'_>| leaves(statement, ends_loop);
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
