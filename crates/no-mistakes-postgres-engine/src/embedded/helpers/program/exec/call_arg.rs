//! Call-site [`CallArg`] projection from execution [`Val`]s.

use super::super::CallArg;
use super::alias::may_hold_sql;
use super::ops::SPREAD;
use super::val::Val;

pub(super) fn call_args(values: &[Val], strict: bool) -> Vec<CallArg> {
    values.iter().map(|v| call_arg(v, strict)).collect()
}

pub(super) fn call_arg(value: &Val, strict: bool) -> CallArg {
    match value {
        Val::Sql(_) => CallArg::Builder,
        Val::Plain => CallArg::NoBuilder,
        Val::Obj(o) => object_arg(&o.props, o.open, strict),
        Val::Arr(xs) if xs.iter().all(|v| call_arg(v, strict) == CallArg::NoBuilder) => {
            CallArg::NoBuilder
        }
        Val::Unknown if strict => CallArg::MayHoldBuilder,
        other if !may_hold_sql(other) => CallArg::NoBuilder,
        _ => CallArg::MayHoldBuilder,
    }
}

/// Projects object properties right-to-left so the last write wins and any key
/// written before a [`SPREAD`] sentinel conservatively becomes `MayHoldBuilder`.
fn object_arg(entries: &[(String, Val)], is_open: bool, strict: bool) -> CallArg {
    let last_spread = entries.iter().rposition(|(k, _)| k == SPREAD);
    let mut props: Vec<(String, CallArg)> = Vec::new();
    for (index, (key, val)) in entries.iter().enumerate().rev() {
        if key == SPREAD || props.iter().any(|(seen, _)| seen == key) {
            continue;
        }
        let arg = if last_spread.is_some_and(|at| index < at) {
            CallArg::MayHoldBuilder
        } else {
            call_arg(val, strict)
        };
        props.push((key.clone(), arg));
    }
    props.reverse();
    let open = is_open || last_spread.is_some();
    if !open && props.iter().all(|(_, v)| *v == CallArg::NoBuilder) {
        CallArg::NoBuilder
    } else {
        CallArg::Object(props, open)
    }
}

#[cfg(test)]
#[path = "call_arg_tests.rs"]
mod tests;
