use super::*;
use invocation_argument::{bound_argument, BoundArgument};

pub(super) fn project(
    flow: &mut ValueFlowResolution<'_, '_>,
    calls: &ParameterCalls<'_>,
    members: &[FlowValue],
    alternatives: &[ResolvedCallSite],
    dispatch: &ResolvedCallSite,
) -> Vec<AssertionMember> {
    let facts = flow.facts;
    let dispatch_call = flow.indexes.file(flow.facts, &dispatch.file);
    let dispatch_call = dispatch_call
        .as_ref()
        .and_then(|index| value_call(dispatch, index));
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
                    default_decision(member, dispatch_call, facts.get_ts_facts(&dispatch.file), slot).map(|runs| (slot, runs))
                })
                .collect::<Vec<_>>();
            let projections = invocations.callbacks
                .iter()
                .filter(|(call, _)| !call.in_conditional_parameters(target)
                    || call.initializer_execution(target, &defaults) == Some(true))
                .map(|(call, parameter)| {
                    let value = match bound_argument(member, parameter.index) {
                        BoundArgument::Known(file, argument) => flow.value(file, argument),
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
                    let site = tracking::exact_callback(flow, call, value);
                    ForwardedAssertionSite {
                        site,
                        table_members: None,
                        canonical_parameter: None,
                    }
                })
                .collect();
            AssertionMember { projections, defaults }
        })
        .collect()
}

fn dispatch_argument(
    flow: &mut ValueFlowResolution<'_, '_>,
    dispatch: &ResolvedCallSite,
    call: Option<&ValueCall>,
    position: usize,
) -> FlowValue {
    let Some(call) = call else {
        return FlowValue::Unknown;
    };
    if call.spread_at.is_some_and(|spread| position >= spread) {
        return FlowValue::Unknown;
    }
    call.arguments.get(position).map_or(FlowValue::Undefined, |argument| {
        flow.value(&dispatch.file, argument)
    })
}

fn default_decision(member: &FlowValue, dispatch: Option<&ValueCall>, caller: Option<&TsFileFacts>, slot: usize) -> Option<bool> {
    let value = match bound_argument(member, slot) {
        BoundArgument::Known(_, value) => value,
        BoundArgument::Unknown => return None,
        BoundArgument::Written(position) => {
            let call = dispatch?;
            if call.spread_at.is_some_and(|spread| position >= spread) {
                return None;
            }
            if sites::defined_literal(caller, call, position) {
                return Some(false);
            }
            let Some(value) = call.arguments.get(position) else { return Some(true) };
            value
        }
    };
    sites::selects_default(value)
}
