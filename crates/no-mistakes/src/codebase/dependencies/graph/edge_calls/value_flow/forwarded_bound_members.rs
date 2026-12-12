use super::*;
use invocation_argument::{bound_argument, BoundArgument};

pub(super) fn project(
    flow: &mut ValueFlowResolution<'_, '_>,
    calls: &ParameterCalls<'_>,
    members: &[FlowValue],
    alternatives: &[ResolvedCallSite],
    dispatch: &ResolvedCallSite,
) -> Vec<Vec<ForwardedAssertionSite>> {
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
                return Vec::new();
            };
            let Some(invocations) = calls.get(&(file.to_path_buf(), *owner)) else {
                return Vec::new();
            };
            invocations
                .iter()
                .filter(|(call, _)| facts.get_ts_facts(&call.file)
                    .is_some_and(|facts| !call.in_conditional_parameters(facts)))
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
                .collect()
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
