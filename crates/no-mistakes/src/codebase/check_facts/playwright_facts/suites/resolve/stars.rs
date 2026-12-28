use super::{CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(PartialEq)]
pub(super) enum Target {
    Playwright,
    Module(PathBuf),
}

// Stop each branch at its first explicit export. A diamond can reach the
// same declaration twice, while distinct providers cannot prove a binding.
pub(super) fn target(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    start: &Path,
    name: &str,
    budget: &mut usize,
) -> Option<Target> {
    if name == "default" {
        return None;
    }
    let mut pending = vec![start.to_path_buf()];
    let mut seen = HashSet::new();
    let mut found = None;
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let ts = &files.get(&path).filter(|f| f.parse_error.is_none())?.ts;
        if ts.exported_bindings.iter().any(|b| b.exported == name) {
            if found.replace(Target::Module(path)).is_some() {
                return None;
            }
            continue;
        }
        for source in &ts.star_reexport_specifiers {
            *budget = budget.checked_sub(1)?;
            if matches!(source.as_str(), "@playwright/test" | "playwright/test") {
                if name == "test" {
                    if matches!(found, Some(Target::Module(_))) {
                        return None;
                    }
                    found = Some(Target::Playwright);
                }
            } else {
                pending.push(resolver.support_path(source, &path)?);
            }
        }
    }
    found
}
