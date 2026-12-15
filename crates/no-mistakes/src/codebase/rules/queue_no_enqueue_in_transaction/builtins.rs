use super::receivers::FileEnv;
use crate::codebase::dependencies::extract::{ValueCall, ValueExpression};
pub(super) use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::builtins::*;

pub(super) fn is_promise_constructor(env: &FileEnv<'_>, call: &ValueCall) -> bool {
    env.builtin_construct_offsets.contains(&call.offset)
        && matches!(&call.callee, ValueExpression::Named { name, .. } if name == "Promise")
}

pub(super) fn has_dynamic_member_argument(
    env: &FileEnv<'_>,
    call: &ValueCall,
    index: usize,
) -> bool {
    env.file_facts
        .value_flow
        .callbacks
        .dynamic_member_arguments
        .contains(&(call.offset, call.end, index))
}

pub(super) fn callback_argument<'a>(
    env: &FileEnv<'a>,
    call: &'a ValueCall,
    index: usize,
) -> Option<&'a ValueExpression> {
    env.file_facts
        .value_flow
        .callbacks
        .arguments
        .get(&(call.offset, call.end, index))
        .or_else(|| call.arguments.get(index))
}
