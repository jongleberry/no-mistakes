use super::{
    resolver, CheckFactPlan, CheckFileFacts, FactRequest, FileIdMap, Path, PathBuf, SourceStore,
};

/// Finds the modules that runner configs take unread values from. A rule can
/// then tell whether it judges such a module on its own.
pub(super) fn project(
    session: FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    let importers: Vec<PathBuf> = plan
        .test_reliability_paths
        .keys()
        .filter(|path| {
            facts.get(path).is_some_and(|file| {
                let mut locations = file.test_reliability.iter();
                locations.any(|location| location.settings_import.is_some())
            })
        })
        .cloned()
        .collect();
    if importers.is_empty() {
        return;
    }
    resolver::with(session, root, sources, plan, |resolver, _| {
        for path in &importers {
            let locations = facts.get_mut(path).into_iter();
            for location in locations.flat_map(|file| &mut file.test_reliability) {
                if let Some(settings) = &mut location.settings_import {
                    settings.module = resolver.resolve(&settings.import.specifier, path);
                }
            }
        }
    });
}
