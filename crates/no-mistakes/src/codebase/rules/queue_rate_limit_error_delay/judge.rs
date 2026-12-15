use crate::codebase::ts_source::facts::TsFileFacts;
pub(super) use no_mistakes_rules_queues::queue_rate_limit_error_delay::judge::*;

pub(super) fn call_arguments(facts: &TsFileFacts, offset: u32) -> CallDelayArgs<'_> {
    let empty = CallDelayArgs::default();
    if facts.operational_error.is_some() || facts.parse_error.is_some() || facts.fatal_parse_error {
        return empty;
    }
    let Some(module) = facts.module_bindings.as_deref() else {
        return empty;
    };
    if !module
        .diagnostics
        .iter()
        .all(crate::codebase::ts_source::module_facts::argument_safe_diagnostic)
    {
        return empty;
    }
    let values = module
        .call_arguments
        .as_deref()
        .and_then(|m| m.get(&offset));
    let provenance = module.path_provenance.as_deref();
    let absent = provenance
        .and_then(|p| p.absent_or_non_finite_args.get(&offset))
        .map(Vec::as_slice);
    let non_numeric = provenance
        .and_then(|p| p.non_numeric_args.get(&offset))
        .map(Vec::as_slice);
    let instance = provenance.and_then(|p| p.instance_properties.get(&offset));
    let call_derived_construct =
        provenance.is_some_and(|p| p.call_derived_constructs.contains(&offset));
    let dynamic_scope = provenance.is_some_and(|p| p.dynamic_scope);
    CallDelayArgs {
        values,
        absent,
        non_numeric,
        incomplete: provenance
            .and_then(|p| p.incomplete_delay_args.get(&offset))
            .map(Vec::as_slice),
        instance,
        call_derived_construct,
        dynamic_scope,
    }
}
