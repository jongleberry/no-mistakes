use super::fact_reads::{
    unrecorded_static_specifier, unrecorded_static_specifier_with_jumps, window_loads_module,
};
use super::text::declarator_text;
use no_mistakes_ts_facts::extract::{
    ExtractedImport, ImportKind, NamespaceFacts, ValueBinding, ValueExpression, ValueFlowFacts,
};
use no_mistakes_ts_facts::fx::fx_map;

#[derive(Clone, Copy)]
pub struct LoadFacts<'a> {
    pub namespaces: &'a NamespaceFacts,
    pub value_flow: &'a ValueFlowFacts,
    pub imports: &'a [ExtractedImport],
}

pub fn missing_local_export_gap(relative: &str, name: &str) -> String {
    format!(
        "`{relative}` has no recorded export offset for `{name}`, so a re-export of an imported SQL fragment is not recovered from source text. Restore the namespace export fact and rerun the check."
    )
}

pub fn missing_static_load_gap(ts: LoadFacts<'_>, source: &str, relative: &str) -> Option<String> {
    has_static_load_miss(ts, source).then(|| {
        format!(
            "`{relative}` has no recorded specifier for a direct `import()` or `require()`, so a write, rebind, or escape of an exported SQL fragment is not recovered from source text. Restore the literal import fact and rerun the check."
        )
    })
}

fn has_static_load_miss(ts: LoadFacts<'_>, source: &str) -> bool {
    computed_direct_load(ts)
        || ts
            .value_flow
            .bindings
            .iter()
            .any(|binding| binding_misses_static_load(ts, source, binding))
        || calls_miss_static_load(ts, source)
}

fn calls_miss_static_load(ts: LoadFacts<'_>, source: &str) -> bool {
    if ts.value_flow.calls.is_empty() {
        return false;
    }
    let mut max_end_by_offset = fx_map();
    for call in &ts.value_flow.calls {
        max_end_by_offset
            .entry(call.offset)
            .and_modify(|end: &mut u32| *end = (*end).max(call.end))
            .or_insert(call.end);
    }
    let jumps = (max_end_by_offset.len() > 1).then(|| super::load_windows::matching_parens(source));
    max_end_by_offset.into_iter().any(|(offset, end)| {
        source
            .get(offset as usize..end as usize)
            .is_some_and(|window| {
                unrecorded_static_specifier_with_jumps(
                    ts.namespaces,
                    window,
                    offset,
                    jumps.as_ref(),
                )
            })
    })
}

fn computed_direct_load(ts: LoadFacts<'_>) -> bool {
    ts.namespaces.computed_created_require
        || ts.imports.iter().any(|import| {
            import.computed && matches!(import.kind, ImportKind::Dynamic | ImportKind::Require)
        })
}

fn binding_misses_static_load(ts: LoadFacts<'_>, source: &str, binding: &ValueBinding) -> bool {
    match &binding.value {
        ValueExpression::Call(start, end) => {
            let Some(window) = source.get(*start as usize..*end as usize) else {
                return false;
            };
            window_loads_module(ts.namespaces, window, *start)
                && unrecorded_static_specifier(ts.namespaces, window, *start)
        }
        _ => {
            let rest = source.get(binding.declared_at as usize..).unwrap_or("");
            let window = declarator_text(rest);
            window_loads_module(ts.namespaces, window, binding.declared_at)
                && unrecorded_static_specifier(ts.namespaces, window, binding.declared_at)
        }
    }
}

#[cfg(test)]
mod tests;
