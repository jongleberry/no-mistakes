mod declared;
use crate::lockfile::pnpm::{PnpmImpactImporter, PnpmImporterDependency};
pub(super) use declared::{scope_optional, Declared};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn importer_change_names(
    old_importers: &[PnpmImpactImporter],
    new_importers: &[PnpmImpactImporter],
    declared: &Declared<'_>,
    fixed: &super::graph::FixedPins,
    changed: impl IntoIterator<Item = String>,
) -> BTreeSet<String> {
    let mut impacted: BTreeSet<String> = changed.into_iter().collect();
    let old_by_path: BTreeMap<_, _> = old_importers
        .iter()
        .map(|importer| (&importer.path, importer))
        .collect();
    let new_by_path: BTreeMap<_, _> = new_importers
        .iter()
        .map(|importer| (&importer.path, importer))
        .collect();
    let paths: BTreeSet<_> = old_importers
        .iter()
        .chain(new_importers)
        .map(|importer| &importer.path)
        .collect();
    for path in paths {
        let old = old_by_path.get(path).copied();
        let new = new_by_path.get(path).copied();
        if old != new {
            add_changed_importer_dependency_names(&mut impacted, declared, fixed, old, new);
        }
    }
    for importer in new_importers.iter().chain(old_importers) {
        for dependency in super::importer_dependencies(importer) {
            if dependency
                .resolution_name
                .as_ref()
                .is_some_and(|name| impacted.contains(name))
                || impacted.contains(&dependency.alias)
            {
                impacted.insert(dependency.alias.clone());
            }
        }
    }
    impacted
}

fn add_changed_importer_dependency_names(
    impacted: &mut BTreeSet<String>,
    declared: &Declared<'_>,
    fixed: &super::graph::FixedPins,
    old: Option<&PnpmImpactImporter>,
    new: Option<&PnpmImpactImporter>,
) {
    for (old, new) in [
        (
            old.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.dependencies.as_slice()
            }),
            new.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.dependencies.as_slice()
            }),
        ),
        (
            old.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.dev_dependencies.as_slice()
            }),
            new.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.dev_dependencies.as_slice()
            }),
        ),
        (
            old.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.optional_dependencies.as_slice()
            }),
            new.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.optional_dependencies.as_slice()
            }),
        ),
        (
            old.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.peer_dependencies.as_slice()
            }),
            new.map_or(&[] as &[PnpmImporterDependency], |importer| {
                importer.peer_dependencies.as_slice()
            }),
        ),
    ] {
        add_changed_dependency_group(impacted, declared, fixed, old, new);
    }
}

fn add_changed_dependency_group(
    impacted: &mut BTreeSet<String>,
    declared: &Declared<'_>,
    fixed: &super::graph::FixedPins,
    old: &[PnpmImporterDependency],
    new: &[PnpmImporterDependency],
) {
    let old_by_alias: BTreeMap<_, _> = old.iter().map(|dep| (&dep.alias, dep)).collect();
    let new_by_alias: BTreeMap<_, _> = new.iter().map(|dep| (&dep.alias, dep)).collect();
    let aliases: BTreeSet<_> = old_by_alias
        .keys()
        .chain(new_by_alias.keys())
        .copied()
        .collect();
    for alias in aliases {
        if let (Some(before), Some(after)) = (old_by_alias.get(alias), new_by_alias.get(alias)) {
            if before.specifier == after.specifier
                && before.resolution_name == after.resolution_name
            {
                if let Some((peers, complete)) =
                    super::graph::changed_peers(&before.version, &after.version, declared)
                {
                    let pair =
                        super::dependency_locator(before).zip(super::dependency_locator(after));
                    // Fixed pins have their own scoped importer seeds. Expanding
                    // the carrier name here also reaches unrelated aliases.
                    if pair.is_some_and(|pair| fixed.contains(&pair)) {
                        continue;
                    }
                    impacted.extend(peers);
                    if complete {
                        continue;
                    }
                }
            }
        }
        for dependency in old_by_alias
            .get(alias)
            .copied()
            .into_iter()
            .chain(new_by_alias.get(alias).copied())
        {
            if old_by_alias.get(alias) != new_by_alias.get(alias) {
                impacted.insert(
                    dependency
                        .resolution_name
                        .clone()
                        .unwrap_or_else(|| dependency.alias.clone()),
                );
                impacted.insert(dependency.alias.clone());
            }
        }
    }
}

pub(super) fn changed_importer_paths(
    previous: &[PnpmImpactImporter],
    current: &[PnpmImpactImporter],
) -> BTreeSet<String> {
    let old_by_path: BTreeMap<_, _> = previous
        .iter()
        .map(|importer| (&importer.path, importer))
        .collect();
    let new_by_path: BTreeMap<_, _> = current
        .iter()
        .map(|importer| (&importer.path, importer))
        .collect();
    old_by_path
        .keys()
        .chain(new_by_path.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|path| old_by_path.get(path) != new_by_path.get(path))
        .cloned()
        .collect()
}
