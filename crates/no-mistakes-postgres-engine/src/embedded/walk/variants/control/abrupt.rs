use super::{select, ScopeVisitor, Snapshot};
use crate::embedded::walk::transaction_flow::exits;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BlockStatement, BreakStatement, ContinueStatement, Expression, Statement};
use oxc_ast_visit::Visit;

/// How a branch leaves its enclosing statement or function for `given` texts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::embedded::walk) struct GivenExits {
    pub(in crate::embedded::walk) throw: bool,
    pub(in crate::embedded::walk) ret: bool,
    pub(in crate::embedded::walk) brk: bool,
    pub(in crate::embedded::walk) cont: bool,
}

impl GivenExits {
    const THROW: Self = Self {
        throw: true,
        ret: false,
        brk: false,
        cont: false,
    };
    const BREAK: Self = Self {
        throw: false,
        ret: false,
        brk: true,
        cont: false,
    };
    const CONTINUE: Self = Self {
        throw: false,
        ret: false,
        brk: false,
        cont: true,
    };

    pub(in crate::embedded::walk) fn any(self) -> bool {
        self.throw || self.ret || self.brk || self.cont
    }

    pub(in crate::embedded::walk) fn union(self, other: Self) -> Self {
        Self {
            throw: self.throw || other.throw,
            ret: self.ret || other.ret,
            brk: self.brk || other.brk,
            cont: self.cont || other.cont,
        }
    }

    pub(in crate::embedded::walk) fn reaches_after_try(self) -> bool {
        self.brk || self.cont
    }

    pub(in crate::embedded::walk) fn past_catch(self) -> Self {
        Self {
            throw: false,
            ..self
        }
    }
}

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

/// How `statement` leaves without falling through, when every path through it
/// leaves with a known exit kind. A `break` counts only when `break_ends_loop`.
pub(in crate::embedded::walk::variants) fn given_exits(
    statement: &Statement<'_>,
    break_ends_loop: bool,
) -> Option<GivenExits> {
    match statement {
        Statement::ThrowStatement(_) => Some(GivenExits::THROW),
        Statement::ReturnStatement(ret) => Some(GivenExits {
            ret: true,
            throw: ret.argument.as_ref().is_some_and(return_expr_can_throw),
            ..GivenExits::default()
        }),
        Statement::ContinueStatement(cont) => cont.label.is_none().then_some(GivenExits::CONTINUE),
        Statement::BreakStatement(brk) => {
            (break_ends_loop && brk.label.is_none()).then_some(GivenExits::BREAK)
        }
        Statement::BlockStatement(block) => block_given_exits(block, break_ends_loop),
        Statement::IfStatement(if_stmt) => Some(
            given_exits(&if_stmt.consequent, break_ends_loop)?
                .union(given_exits(if_stmt.alternate.as_ref()?, break_ends_loop)?),
        ),
        _ => None,
    }
}

pub(in crate::embedded::walk) fn block_given_exits(
    block: &BlockStatement<'_>,
    break_ends_loop: bool,
) -> Option<GivenExits> {
    given_exits(block.body.last()?, break_ends_loop)
}

fn return_expr_can_throw(expr: &Expression<'_>) -> bool {
    !matches!(
        unwrap_ts_wrappers(expr),
        Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::Identifier(_)
    )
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
