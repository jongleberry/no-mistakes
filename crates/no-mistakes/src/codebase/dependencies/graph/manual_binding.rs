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
    let mut source = binding.0.as_str();
    let mut name = binding.1.as_str();
    let mut current = path.to_path_buf();
    let mut seen = std::collections::HashSet::new();
    let mut result = Runner::Proven;
    loop {
        if runner_export(source, name) {
            return result;
        }
        let Some(next) = resolver.resolve_for_load(source, &current, ImportKind::Static) else {
            return Runner::Unrelated;
        };
        if !seen.insert((next.clone(), name)) {
            return Runner::Unrelated;
        }
        let Some(file) = facts.get_ts_facts(&next) else {
            return Runner::Unrelated;
        };
        current = next;
        let Some(export) = file.exported_bindings.iter().find(|e| e.exported == name) else {
            // Explicit exports shadow stars. Competing stars may be ambiguous.
            match file.star_reexport_specifiers.as_slice() {
                [star] if name != "default" => {
                    source = star;
                    continue;
                }
                stars if stars.iter().any(|star| runner_export(star, name)) => {
                    return Runner::Uncertain
                }
                _ => return Runner::Unrelated,
            }
        };
        if let Some(specifier) = &export.specifier {
            source = specifier;
            name = &export.local;
            continue;
        }
        let mut local = &export.local;
        if let Some(alias) = file.manual_forwards.iter().find(|a| a.local == *local) {
            local = &alias.input;
            if alias.wrapped {
                result = Runner::Uncertain;
            }
        }
        let Some(import) = file
            .imported_bindings
            .iter()
            .find(|i| !i.is_type_only && i.local == *local)
        else {
            return Runner::Unrelated;
        };
        source = &import.specifier;
        name = &import.imported;
    }
}
