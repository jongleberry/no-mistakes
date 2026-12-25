use super::{CheckFactPlan, CheckFileFacts, FileIdMap, PathBuf};
use crate::codebase::ts_resolver::ImportResolution;

/// The runner configs that take unread values from other modules.
pub(super) fn importers(plan: &CheckFactPlan, facts: &FileIdMap<CheckFileFacts>) -> Vec<PathBuf> {
    let paths = plan.test_reliability_paths.keys();
    let imports = |path: &&PathBuf| {
        facts.get(path).is_some_and(|file| {
            let mut locations = file.test_reliability.iter();
            locations.any(|location| location.settings_import.is_some())
        })
    };
    paths.filter(imports).cloned().collect()
}

/// Finds those modules. A rule can then tell whether it judges one on its own.
pub(super) fn resolve(
    resolver: &dyn ImportResolution,
    importers: &[PathBuf],
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    for path in importers {
        let locations = facts.get_mut(path).into_iter();
        for location in locations.flat_map(|file| &mut file.test_reliability) {
            if let Some(settings) = &mut location.settings_import {
                settings.module = resolver.resolve(&settings.import.specifier, path);
            }
        }
    }
}
