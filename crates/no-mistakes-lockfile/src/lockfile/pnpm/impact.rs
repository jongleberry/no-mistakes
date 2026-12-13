use crate::lockfile::pnpm::{
    parse_importers_for_impact, PnpmImpactImporter, PnpmImporterDependency,
};
use std::collections::{BTreeMap, BTreeSet};

mod graph;
mod importer_changes;
use graph::{changed_locator_closures, dependency_locator, env_changed_package_names};
use importer_changes::importer_change_names;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PnpmLocator {
    name: String,
    version: String,
    peer_context: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct PnpmLockfileImpact {
    pub names: Vec<String>,
    /// Transitive package names covered by a direct importer dependency.
    /// Probed as optional seeds so publicly hoisted direct imports still select
    /// tests without emitting `package-dependency-untraceable` when unimported.
    pub optional_names: Vec<String>,
    pub importer_paths: BTreeMap<String, Vec<String>>,
}

/// Direct package names whose importers can be affected by changed resolved
/// packages. Transitive packages covered by an importer dependency trace
/// through that direct dependency instead of emitting an untraceable seed.
#[doc(hidden)]
pub fn plan_impact(
    old: &str,
    new: &str,
    changed: impl IntoIterator<Item = String>,
) -> PnpmLockfileImpact {
    let previous = parse_importers_for_impact(old);
    let current = parse_importers_for_impact(new);
    let before = importer_locator_index(&previous);
    let after = importer_locator_index(&current);
    let declared: BTreeSet<_> = before
        .keys()
        .chain(after.keys())
        .map(|key| key.name.as_str())
        .collect();
    let changes = |names| importer_change_names(&previous, &current, &declared, names);
    let mut names = BTreeSet::new();
    let mut covered_names = BTreeSet::new();
    let mut optional_candidates = BTreeSet::new();
    let mut paths: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for entry in changed_locator_closures(old, new, &before, &after, &declared) {
        let index = if entry.is_new { &after } else { &before };
        let mut covered = false;
        for locator in &entry.closure {
            let Some(matches) = index.get(locator) else {
                continue;
            };
            covered = true;
            for (importer_path, alias) in matches {
                names.insert(locator.name.clone());
                paths
                    .entry(locator.name.clone())
                    .or_default()
                    .insert(importer_path.clone());
                if alias != &locator.name {
                    names.insert(alias.clone());
                    paths
                        .entry(alias.clone())
                        .or_default()
                        .insert(importer_path.clone());
                }
            }
        }
        if covered {
            covered_names.insert(entry.locator.name);
            optional_candidates.extend(entry.closure.into_iter().map(|locator| locator.name));
        } else {
            names.extend(entry.closure.into_iter().map(|locator| locator.name));
        }
    }

    let direct_importer_names = changes(Vec::new());
    let changed_importers = changed_importer_paths(&previous, &current);
    for importer in current.iter().chain(&previous) {
        if !changed_importers.contains(&importer.path) {
            continue;
        }
        for dependency in importer_dependencies(importer) {
            for name in [dependency.resolution_name.as_ref(), Some(&dependency.alias)]
                .into_iter()
                .flatten()
            {
                if direct_importer_names.contains(name) {
                    names.insert(name.clone());
                    paths
                        .entry(name.clone())
                        .or_default()
                        .insert(importer.path.clone());
                }
            }
        }
    }
    names.extend(direct_importer_names);
    let env_changed = env_changed_package_names(old, new);
    let uncovered_changed: Vec<String> = changed
        .into_iter()
        .filter(|name| !covered_names.contains(name) || env_changed.contains(name))
        .collect();
    names.extend(changes(uncovered_changed));
    let optional_names = optional_candidates
        .into_iter()
        .filter(|name| !names.contains(name))
        .collect();

    PnpmLockfileImpact {
        names: names.into_iter().collect(),
        optional_names,
        importer_paths: paths
            .into_iter()
            .map(|(name, paths)| (name, paths.into_iter().collect()))
            .collect(),
    }
}

/// Direct package names whose importers can be affected by changed resolved
/// packages. This keeps lockfile planning on the shared pnpm parser rather
/// than trying to infer ownership from a second YAML reader.
#[doc(hidden)]
pub fn impact_names(
    old: &str,
    new: &str,
    changed: impl IntoIterator<Item = String>,
) -> Vec<String> {
    plan_impact(old, new, changed).names
}

/// Importer paths which directly resolve each affected package name. This is
/// internal planning metadata; the public parser keeps its original shape.
#[doc(hidden)]
pub fn impact_importer_paths(
    old: &str,
    new: &str,
    _names: &[String],
) -> BTreeMap<String, Vec<String>> {
    plan_impact(old, new, std::iter::empty()).importer_paths
}

fn importer_locator_index(
    importers: &[PnpmImpactImporter],
) -> BTreeMap<PnpmLocator, Vec<(String, String)>> {
    let mut index: BTreeMap<PnpmLocator, Vec<(String, String)>> = BTreeMap::new();
    for importer in importers {
        for dependency in importer_dependencies(importer) {
            if let Some(locator) = dependency_locator(dependency) {
                index
                    .entry(locator)
                    .or_default()
                    .push((importer.path.clone(), dependency.alias.clone()));
            }
        }
    }
    index
}

fn importer_dependencies(
    importer: &PnpmImpactImporter,
) -> impl Iterator<Item = &PnpmImporterDependency> {
    importer
        .dependencies
        .iter()
        .chain(&importer.dev_dependencies)
        .chain(&importer.optional_dependencies)
        .chain(&importer.peer_dependencies)
}

fn changed_importer_paths(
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
