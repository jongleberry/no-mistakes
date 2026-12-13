use super::*;
use invocation_argument::{bound_argument, BoundArgument};

pub(super) fn project(
    flow: &mut ValueFlowResolution<'_, '_>,
    calls: &ParameterCalls<'_>,
    members: &[FlowValue],
    alternatives: &[ResolvedCallSite],
    dispatch: Option<&ResolvedCallSite>,
) -> Vec<AssertionMember> {
    let facts = flow.facts;
    let dispatch_index = dispatch.and_then(|d| flow.indexes.file(flow.facts, &d.file));
    let dispatch_call = dispatch
        .zip(dispatch_index.as_ref())
        .and_then(|(d, index)| value_call(d, index));
    let dispatch_facts = dispatch.and_then(|d| facts.get_ts_facts(&d.file));
    members
        .iter()
        .zip(alternatives)
        .map(|(member, alternative)| {
            let Some(
                NodeId::Symbol {
                    file,
                    callable_id: Some(owner),
                    ..
                },
            ) = &alternative.target_node
            else {
                return AssertionMember::default();
            };
            let Some(invocations) = calls.get(&(file.to_path_buf(), *owner)) else {
                return AssertionMember::default();
            };
            let Some(target) = facts.get_ts_facts(file) else { return AssertionMember::default() };
            let defaults = invocations.slots.iter()
                .filter_map(|&slot| {
                    default_decision(member, dispatch_call, dispatch_facts, slot).map(|runs| (slot, runs))
                })
                .collect::<Vec<_>>();
            let projections = invocations.callbacks
                .iter()
                .filter_map(|(call, parameter)| {
                    let execution = call.callback_execution(target, &defaults);
                    if execution == Some(false) {
                        return None;
                    }
                    let value = match bound_argument(member, parameter.index) {
                        BoundArgument::Known(file, argument, _) => flow.value(file, argument),
                        BoundArgument::Unknown => FlowValue::Unknown,
                        BoundArgument::Written(position) => {
                            dispatch_argument(flow, dispatch, dispatch_call, position)
                        }
                    };
                    let value = if value.is_undefined() {
                        flow.parameter_default(file, parameter)
                    } else {
                        value
                    };
                    let site = if execution.is_none() {
                        unknown_projection(call)
                    } else {
                        tracking::exact_callback(flow, call, value)
                    };
                    Some(ForwardedAssertionSite {
                        site,
                        table_members: None,
                        failed_sources: std::mem::take(&mut flow.callback_failures),
                        canonical_parameter: None,
                    })
                })
                .collect();
            AssertionMember { projections, defaults }
        })
        .collect()
}

fn dispatch_argument(
    flow: &mut ValueFlowResolution<'_, '_>,
    dispatch: Option<&ResolvedCallSite>,
    call: Option<&ValueCall>,
    position: usize,
) -> FlowValue {
    let Some(dispatch) = dispatch else {
        return FlowValue::Unknown;
    };
    invocation_argument::written_argument(call, position, |argument| {
        flow.value(&dispatch.file, argument)
    })
    .unwrap_or(FlowValue::Undefined)
}

fn default_decision(member: &FlowValue, dispatch: Option<&ValueCall>, caller: Option<&TsFileFacts>, slot: usize) -> Option<bool> {
    let value = match bound_argument(member, slot) {
        BoundArgument::Known(_, _, true) => return Some(false),
        BoundArgument::Known(_, value, false) => value,
        BoundArgument::Unknown => return None,
        BoundArgument::Written(position) => {
            let call = dispatch?;
            if call.spread_at.is_some_and(|spread| position >= spread) {
                return None;
            }
            if invocation_argument::defined_literal(caller, call, position) {
                return Some(false);
            }
            let Some(value) = call.arguments.get(position) else { return Some(true) };
            value
        }
    };
    sites::selects_default(value)
}
