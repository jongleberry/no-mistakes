use super::ExportKey;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::testing_analysis::reliability::Location;
use crate::codebase::ts_resolver::ImportResolution;
use crate::fx::PathSet;
use no_mistakes_testing_engine::test_reliability::{
    playwright_provenance::ImportRef, ExportedProjectLists, Position, SettingsImport, Shape,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Kind {
    List(bool),
    Project(bool),
    Identity,
}

impl Kind {
    /// An identity contributes no settings of its own. The caller supplies them.
    pub(super) fn locations<'a>(
        self,
        exported: &'a ExportedProjectLists,
        name: &str,
    ) -> Option<&'a [Location]> {
        let (value, vitest) = match self {
            Self::List(vitest) => (exported.lists.get(name)?, vitest),
            Self::Project(vitest) => (exported.projects.get(name)?, vitest),
            Self::Identity => return exported.identities.contains(name).then_some(&[]),
        };
        Some(if vitest {
            &value.vitest
        } else {
            &value.playwright
        })
    }
}

fn requested(location: &Location) -> Option<(Kind, &SettingsImport)> {
    let Shape::UnreadRetry(target, position) = location.shape else {
        return None;
    };
    let settings = location.settings_import.as_ref()?;
    if !settings.members.is_empty() {
        return None;
    }
    let vitest = target == "Vitest test.retry";
    let kind = match position {
        Position::Projects if !settings.called => Kind::List(vitest),
        Position::Project if !settings.called => Kind::Project(vitest),
        Position::Config if settings.argument.is_some() => Kind::Identity,
        _ => return None,
    };
    Some((kind, settings))
}

pub(super) fn imported_target(
    location: &Location,
    visible: &PathSet,
) -> Option<(PathBuf, Arc<str>, Kind)> {
    let (kind, settings) = requested(location)?;
    let module = settings.module.as_ref()?;
    is_repo_module(visible, module)
        .then(|| (module.clone(), Arc::clone(&settings.import.name), kind))
}

pub(super) fn nested_target(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    from: &Path,
    location: &Location,
) -> Option<(ExportKey, Kind)> {
    let (kind, settings) = requested(location)?;
    Some((
        resolve_repo_key(resolver, visible, from, &settings.import)?,
        kind,
    ))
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
