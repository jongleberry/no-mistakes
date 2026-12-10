use super::*;
use invocation_argument::{bound_argument, BoundArgument};

pub(super) fn project(
    flow: &mut ValueFlowResolution<'_, '_>,
    calls: &ParameterCalls<'_>,
    members: &[FlowValue],
    alternatives: &[ResolvedCallSite],
    edges: &mut Vec<Edge>,
) -> Vec<Vec<ForwardedAssertionSite>> {
    members
        .iter()
        .zip(alternatives)
        .map(|(member, alternative)| {
            let FlowValue::Bound { arguments, .. } = member.executor() else {
                return Vec::new();
            };
            let Some(
                member @ NodeId::Symbol {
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
                .filter_map(|(call, slot)| {
                    let BoundArgument::Known(file, argument) = bound_argument(arguments, *slot)
                    else {
                        return None;
                    };
                    let value = flow.value(file, argument);
                    let mut site = unknown_projection(call);
                    apply_value::apply_value(
                        flow.inputs,
                        flow.facts,
                        flow.indexes,
                        &mut site,
                        value,
                        false,
                    );
                    edges.extend(
                        site.target_nodes().map(|target| {
                            (member.clone(), target.clone(), EdgeKind::AssertionOwner)
                        }),
                    );
                    Some(ForwardedAssertionSite {
                        site,
                        table_members: None,
                        canonical_parameter: None,
                    })
                })
                .collect()
        })
        .collect()
}
