use super::{ImportKind, TsFactLookup, WorkspaceFallbackResolver};
use crate::codebase::ts_resolver::ImportResolution;
use std::path::Path;

pub(super) enum Runner {
    Proven,
    Uncertain,
    Unrelated,
}

fn runner_export(source: &str, name: &str) -> bool {
    matches!(
        (source, name),
        ("vitest", "vi" | "vitest") | ("@jest/globals", "jest")
    )
}

/// Only report an opaque wrapper after tracing its input to a real runner.
/// A matching method name or a missing export alone is insufficient.
pub(super) fn runner(
    path: &Path,
    binding: &(String, String),
    resolver: &WorkspaceFallbackResolver<'_>,
    facts: &dyn TsFactLookup,
) -> Runner {
    // Traverse the union of star exports once per (module, export). An
    // unrelated explicit definition competes with a runner, an absent name
    // does not. Cycles and diamonds need no second visit.
    let mut pending = vec![(path.to_path_buf(), binding.0.as_str(), binding.1.as_str())];
    let mut seen = std::collections::HashSet::new();
    let mut found = false;
    let mut uncertain = false;
    while let Some((current, source, name)) = pending.pop() {
        if runner_export(source, name) {
            uncertain |= found;
            found = true;
            continue;
        }
        let Some(next) = resolver.resolve_for_load(source, &current, ImportKind::Static) else {
            uncertain = true;
            continue;
        };
        if !seen.insert((next.clone(), name)) {
            continue;
        }
        let Some(file) = facts.get_ts_facts(&next) else {
            uncertain = true;
            continue;
        };
        let Some(export) = file.exported_bindings.iter().find(|e| e.exported == name) else {
            if name != "default" {
                pending.extend(
                    file.star_reexport_specifiers
                        .iter()
                        .map(|star| (next.clone(), star.as_str(), name)),
                );
            }
            continue;
        };
        if let Some(specifier) = &export.specifier {
            pending.push((next, specifier, &export.local));
            continue;
        }
        let mut local = &export.local;
        let mut aliases = std::collections::HashSet::new();
        while let Some(alias) = file.manual_forwards.iter().find(|a| a.local == *local) {
            if !aliases.insert(local) {
                break;
            }
            local = &alias.input;
            uncertain |= alias.wrapped;
        }
        if let Some(import) = file
            .imported_bindings
            .iter()
            .find(|i| !i.is_type_only && i.local == *local)
        {
            pending.push((next, &import.specifier, &import.imported));
        } else {
            uncertain = true;
        }
    }
    match (found, uncertain) {
        (false, _) => Runner::Unrelated,
        (true, true) => Runner::Uncertain,
        (true, false) => Runner::Proven,
    }
}
