use crate::lockfile::pnpm::{PnpmImpactImporter, PnpmImporterDependency};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn importer_change_names(
    old_importers: &[PnpmImpactImporter],
    new_importers: &[PnpmImpactImporter],
    declared: &BTreeSet<&str>,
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
            add_changed_importer_dependency_names(&mut impacted, declared, old, new);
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
    declared: &BTreeSet<&str>,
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
        add_changed_dependency_group(impacted, declared, old, new);
    }
}

fn add_changed_dependency_group(
    impacted: &mut BTreeSet<String>,
    declared: &BTreeSet<&str>,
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
                if let Some(peers) = super::graph::changed_peers(&before.version, &after.version) {
                    let all_declared = peers.iter().all(|name| declared.contains(name.as_str()));
                    impacted.extend(
                        peers
                            .into_iter()
                            .filter(|name| declared.contains(name.as_str())),
                    );
                    if all_declared {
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
