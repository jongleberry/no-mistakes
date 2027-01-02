use super::{enumerates, Enumerator, FxHashSet};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;

/// A top-level CommonJS export withholds argument facts. Independent selector
/// facts can still prove every direct scan has its own call-site verdict.
pub(super) fn covered(
    ts: &TsFileFacts,
    load: u32,
    resolved: &FxHashSet<u32>,
    extra: &[Enumerator],
) -> bool {
    if ts.parse_error.is_some() || ts.operational_error.is_some() || ts.fatal_parse_error {
        return false;
    }
    let Some(module) = ts.module_bindings.as_deref() else {
        return false;
    };
    let Some(calls) = module.direct_require_calls.get(&load) else {
        return false;
    };
    commonjs_exports(ts)
        && calls.iter().any(|(offset, _)| resolved.contains(offset))
        && calls.iter().all(|(offset, name)| {
            resolved.contains(offset)
                || (!enumerates("fs", name, extra)
                    && matches!(name.as_str(), "existsSync" | "readFileSync"))
        })
}

pub(in crate::live_scan) fn commonjs_exports(ts: &TsFileFacts) -> bool {
    ts.module_bindings.as_deref().is_some_and(|module| {
        !module.diagnostics.is_empty()
            && module.diagnostics.iter().all(|d| {
                d.message == "CommonJS module/export objects are unsupported"
                    && d.span
                        .as_ref()
                        .is_some_and(|span| module.importer_safe.contains(&(span.start, span.end)))
            })
    })
}
