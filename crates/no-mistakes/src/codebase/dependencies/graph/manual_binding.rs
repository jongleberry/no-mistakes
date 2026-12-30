use super::{ImportKind, TsFactLookup, WorkspaceFallbackResolver};
use crate::codebase::ts_resolver::ImportResolution;
use std::path::Path;

/// Follow explicit value exports, including a locally renamed import. A cycle
/// or a local object with a matching method cannot establish runner identity.
pub(super) fn runner(
    path: &Path,
    binding: &(String, String),
    resolver: &WorkspaceFallbackResolver<'_>,
    facts: &dyn TsFactLookup,
) -> bool {
    let mut source = binding.0.as_str();
    let mut name = binding.1.as_str();
    let mut current = path.to_path_buf();
    let mut seen = std::collections::HashSet::new();
    loop {
        match source {
            "vitest" => return matches!(name, "vi" | "vitest"),
            "@jest/globals" => return name == "jest",
            _ => {}
        }
        let Some(next) = resolver.resolve_for_load(source, &current, ImportKind::Static) else {
            return false;
        };
        if !seen.insert((next.clone(), name)) {
            return false;
        }
        let Some(file) = facts.get_ts_facts(&next) else {
            return false;
        };
        let Some(export) = file.exported_bindings.iter().find(|e| e.exported == name) else {
            return false;
        };
        if let Some(specifier) = &export.specifier {
            source = specifier;
            name = &export.local;
        } else if let Some(import) = file
            .imported_bindings
            .iter()
            .find(|i| !i.is_type_only && i.local == export.local)
        {
            source = &import.specifier;
            name = &import.imported;
        } else {
            return false;
        }
        current = next;
    }
}
