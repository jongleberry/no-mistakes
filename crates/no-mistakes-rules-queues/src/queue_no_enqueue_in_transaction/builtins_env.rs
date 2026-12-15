use super::host::TransactionRuleHost;
use super::receivers::FileEnv;
use no_mistakes_ts_facts::extract::{ValueCall, ValueExpression};

pub(super) fn is_promise_constructor<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    call: &ValueCall,
) -> bool {
    env.builtin_construct_offsets.contains(&call.offset)
        && matches!(&call.callee, ValueExpression::Named { name, .. } if name == "Promise")
}

pub(super) fn has_dynamic_member_argument<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    call: &ValueCall,
    index: usize,
) -> bool {
    env.file_facts
        .value_flow
        .callbacks
        .dynamic_member_arguments
        .contains(&(call.offset, call.end, index))
}

pub(super) fn callback_argument<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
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

pub(super) fn is_global_object_method<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    call: &ValueCall,
    target: &str,
) -> bool {
    let ValueExpression::Member(receiver, method) = &call.callee else {
        return false;
    };
    if call.bound || method != target {
        return false;
    }
    match receiver.as_ref() {
        ValueExpression::Named {
            name, scope: None, ..
        } => name == "Object" && !env.imports.contains_key("Object"),
        ValueExpression::Member(root, prop) if prop == "Object" => matches!(
            root.as_ref(),
            ValueExpression::Named { name, scope: None, .. }
                if matches!(name.as_str(), "globalThis" | "window" | "self" | "global")
                    && !env.imports.contains_key(name.as_str())
        ),
        _ => false,
    }
}
