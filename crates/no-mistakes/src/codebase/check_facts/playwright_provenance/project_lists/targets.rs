use super::ExportKey;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::testing_analysis::reliability::Location;
use crate::codebase::ts_resolver::ImportResolution;
use crate::fx::PathSet;
use no_mistakes_testing_engine::test_reliability::{
    playwright_provenance::ImportRef, Position, Shape,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn imported_list_target(
    location: &Location,
    visible: &PathSet,
) -> Option<(PathBuf, Arc<str>, bool)> {
    let Shape::UnreadRetry(target, Position::Projects) = location.shape else {
        return None;
    };
    let settings = location.settings_import.as_ref()?;
    if settings.called || !settings.members.is_empty() {
        return None;
    }
    let module = settings.module.as_ref()?;
    is_repo_module(visible, module).then(|| {
        (
            module.clone(),
            Arc::clone(&settings.import.name),
            target == "Vitest test.retry",
        )
    })
}

pub(super) fn nested_target(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    from: &Path,
    location: &Location,
) -> Option<ExportKey> {
    if !matches!(location.shape, Shape::UnreadRetry(_, Position::Projects)) {
        return None;
    }
    let settings = location.settings_import.as_ref()?;
    if settings.called || !settings.members.is_empty() {
        return None;
    }
    resolve_repo_key(resolver, visible, from, &settings.import)
}

pub(super) fn resolve_repo_key(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    from: &Path,
    import: &ImportRef,
) -> Option<ExportKey> {
    let file = resolver.resolve(&import.specifier, from)?;
    is_repo_module(visible, &file).then(|| (file, Arc::clone(&import.name)))
}

fn is_repo_module(visible: &PathSet, path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let declaration =
        name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts");
    visible.contains(path) && is_indexable(path) && !declaration
}

pub(super) fn changes_target(
    resolver: &dyn ImportResolution,
    file: &Path,
    facts: &CheckFileFacts,
    (target_file, target_name): &ExportKey,
) -> bool {
    facts.exported_project_lists.as_ref().is_some_and(|lists| {
        lists.changed_imports.iter().any(|changed| {
            resolver.resolve(&changed.specifier, file).as_ref() == Some(target_file)
                && (changed.name.as_ref() == "*" || changed.name.as_ref() == target_name.as_ref())
        })
    })
}
