use super::retry::{assignment, name, subset};
use super::syntax::{kwarg, str_literal};
use crate::facts::{DynamoOpKind, DynamoOperationFact, DynamoPaginationState};
use ruff_python_ast::{CmpOp, Expr, ExprCall, Stmt, StmtWhile};
use ruff_text_size::{Ranged, TextSize};

const KEY: &str = "LastEvaluatedKey";

// Only follow an unconditional page replacement. A guard, early exit or
// mutation of the response can cap traversal independently of the request.
pub(super) fn continuation(node: &StmtWhile) -> Option<TextSize> {
    let Expr::Compare(test) = node.test.as_ref() else {
        return None;
    };
    let [key, response] = &*test.operands else {
        return None;
    };
    if *test.ops != [CmpOp::In] || str_literal(key).as_deref() != Some(KEY) {
        return None;
    }
    let response = name(response)?;
    let body = match node.body.as_slice() {
        [Stmt::Try(block)] if block.orelse.is_empty() && block.finalbody.is_empty() => {
            block.body.as_slice()
        }
        body => body,
    };
    let (first, rest) = body.split_first()?;
    let (target, Expr::Call(call)) = assignment(first)? else {
        return None;
    };
    let only_counters = rest.iter().all(
        |stmt| matches!(stmt, Stmt::AugAssign(a) if name(&a.target).is_some_and(|n| n != response)),
    );
    if !only_counters
        || target != response
        || kwarg(call, "Limit").is_some()
        || !subset(kwarg(call, "ExclusiveStartKey")?, response, KEY)
    {
        return None;
    }
    Some(call.start())
}

pub(super) fn apply(offset: Option<TextSize>, call: &ExprCall, op: &mut DynamoOperationFact) {
    if offset == Some(call.start())
        && matches!(op.operation, DynamoOpKind::Scan | DynamoOpKind::Query)
    {
        op.pagination = DynamoPaginationState::UnboundedPaginator;
    }
}
