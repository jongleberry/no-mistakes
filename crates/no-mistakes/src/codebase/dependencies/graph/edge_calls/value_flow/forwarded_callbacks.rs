use super::*;
use std::path::PathBuf;
#[path = "forwarded_bound_members.rs"]
mod bound_members;
#[path = "forwarded_input_tracking.rs"]
mod tracking;
#[path = "forwarded_sites.rs"]
mod sites;
pub(super) use sites::{assertion_execution_site, invoked_parameter, is_generator_target};
use sites::{record_edges, unknown_projection, value_call};

type ParameterCalls<'a> = FxHashMap<(PathBuf, CallableId), Vec<(&'a ResolvedCallSite, ValueParameter)>>;

pub(in super::super::super) fn project_forwarded_callbacks(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    let mut parameter_calls: ParameterCalls<'_> = fx_map();
    for site in &pass.sites {
        if let Some((parameter, in_body)) = invoked_parameter(site, facts, indexes) {
            if let Some(owner) = site.caller_id {
                pass.assertion_sites
                    .parameter_invocations
                    .entry(site.file.clone())
                    .or_default()
                    .insert(
                        site.offset,
                        ForwardedAssertionSite {
                            site: unknown_projection(site),
                            table_members: None,
                            failed_sources: Default::default(),
                            canonical_parameter: None,
                        },
                    );
                // Parameter initializers execute conditionally. Preserve the
                // unknown occurrence until the active entry can prove it runs.
                if in_body {
                    parameter_calls
                        .entry((site.file.clone(), owner))
                        .or_default()
                        .push((site, parameter));
                }
            }
        }
    }
    if parameter_calls.is_empty() {
        return;
    }
    let cache = ParameterCache::for_callback_ownership();
    let phases = execution_phases::ModuleWriterPhases::default();
    let incoming = ParameterInputs::default();
    let mut flow = ValueFlowResolution::new(
        inputs,
        facts,
        resolver,
        indexes,
        ValueInputs {
            module_writer_phases: &phases,
            cache: &cache,
            incoming: &incoming,
            supers: &pass.super_constructors,
            replacements: None,
        },
        false,
    );

    let mut demands = Vec::new();
    for outer in pass.sites.iter().chain(&pass.assertion_sites.sites) {
        let Some(target) = &outer.target_node else {
            continue;
        };
        let target =
            constructors::invocation_target(&pass.constructor_routes, outer.invocation, target);
        let NodeId::Symbol {
            file,
            callable_id: Some(owner),
            ..
        } = target
        else {
            continue;
        };
        let Some(calls) = parameter_calls.get(&(file.to_path_buf(), *owner)) else {
            continue;
        };
        let Some(index) = indexes.file(facts, &outer.file) else {
            continue;
        };
        let forwards_arguments = match outer.invocation {
            InvocationKind::Call | InvocationKind::Construct => true,
            InvocationKind::Callback => index.values.forwarded_callbacks.contains(&outer.offset),
            _ => false,
        };
        if !forwards_arguments {
            continue;
        }
        let (Some(file_facts), Some(call)) =
            (facts.get_ts_facts(&outer.file), value_call(outer, &index))
        else {
            continue;
        };
        if !assertion_execution_site(outer, file_facts) {
            continue;
        }
        let table = file_facts.value_flow.for_of.runner_dispatches.get(&outer.offset);
        for (inner, parameter) in calls {
            let mut require_all_targets = false;
            let mut canonical_parameter = None;
            let value = flow
                .invocation_argument_with(
                    &outer.file,
                    call,
                    parameter.index,
                    |flow, file, position, expression| {
                        if let Some((_, members)) =
                            table.filter(|(argument, _)| Some(*argument) == position)
                        {
                            require_all_targets = true;
                            return FlowValue::Choice(
                                members
                                    .iter()
                                    .map(|member| flow.value(&outer.file, member))
                                    .collect(),
                            );
                        }
                        canonical_parameter = invocation_argument::invocation_parameter(
                            &index,
                            (file, &outer.file),
                            call.context,
                            expression,
                        );
                        flow.value(file, expression)
                    },
                )
                .filter(|value| !value.is_undefined())
                .unwrap_or_else(|| flow.parameter_default(file, parameter));
            let failed_sources = std::mem::take(&mut flow.callback_failures);
            if let (Some(caller), Some(parameter)) = (outer.caller_id, canonical_parameter) {
                demands.push((outer.file.clone(), caller, parameter));
            }
            let (site, table_members) = if let (true, FlowValue::Choice(members)) =
                (require_all_targets, &value)
            {
                let mut site = unknown_projection(inner);
                apply_value::apply_value(inputs, facts, indexes, &mut site, value.clone(), false);
                let projections = bound_members::project(
                    &mut flow,
                    &parameter_calls,
                    members,
                    &site.alternatives,
                    inner,
                );
                (site, Some(projections))
            } else {
                (tracking::exact_callback(&flow, inner, value), None)
            };
            record_edges(
                inputs,
                facts,
                outer,
                (&site, table_members.as_deref()),
                &mut pass.assertion_edges,
            );
            pass.assertion_sites
                .forwarded
                .entry(outer.file.clone())
                .or_default()
                .entry((outer.offset, outer.invocation))
                .or_default()
                .push(ForwardedAssertionSite {
                    site,
                    table_members,
                    failed_sources,
                    canonical_parameter,
                });
        }
    }
    tracking::track_inputs(
        &mut flow,
        &mut pass.assertion_sites,
        &pass.sites,
        &pass.constructor_routes,
        demands,
    );
}
