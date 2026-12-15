use super::host::RateLimitFileFacts;
use super::judge::CallDelayArgs;
use no_mistakes_ts_facts::module_facts::argument_safe_diagnostic;

/// Extract call delay argument evidence for `offset` when module facts are clean and safe.
pub fn call_arguments(facts: RateLimitFileFacts<'_>, offset: u32) -> CallDelayArgs<'_> {
    let empty = CallDelayArgs::default();
    if facts.operational_error.is_some() || facts.parse_error.is_some() || facts.fatal_parse_error {
        return empty;
    }
    let Some(module) = facts.module_bindings else {
        return empty;
    };
    if !module.diagnostics.iter().all(argument_safe_diagnostic) {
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

#[cfg(test)]
#[path = "judge_args_tests.rs"]
mod tests;
