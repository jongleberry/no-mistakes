use super::coverage::resolve_component_key;
use super::types::component_key;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, ImportResolution};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::react_traits::report::types::ComponentFacts;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn transitive_covered_components(
    root: &Path,
    project_root: &Path,
    shared: &CheckFactMap,
    direct: &BTreeSet<String>,
    (component_keys, all_component_keys): (&HashSet<String>, &HashSet<String>),
    resolver: &dyn ImportResolution,
    demand: Option<&super::source_failures::SourceFailures<'_>>,
) -> BTreeSet<String> {
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment("storybook.transitive_coverage.scans", 1);
    }
    let mut covered = direct.clone();
    let mut queue: VecDeque<String> = direct.iter().cloned().collect();
    let components = components_by_key(root, project_root, shared);
    while let Some(key) = queue.pop_front() {
        if let Some((file, _)) = key.rsplit_once('#') {
            if let Some(demand) = demand {
                demand.require(&no_mistakes_core::config::resolve(
                    project_root,
                    Path::new(file),
                ));
            }
        }
        let Some((file, component)) = components.get(&key) else {
            continue;
        };
        for (target, name) in rendered_children(root, file, component, resolver) {
            // A barrel re-exports the component from the file that defines it.
            let child = resolve_component_key(
                project_root,
                shared,
                &target,
                name,
                all_component_keys,
                resolver,
                (&mut HashSet::new(), demand),
            )
            .unwrap_or_else(|| component_key(&relative_slash_path(project_root, &target), name));
            if covered.insert(child.clone()) {
                queue.push_back(child);
            }
        }
    }
    covered
        .into_iter()
        .filter(|key| component_keys.contains(key) || direct.contains(key))
        .collect()
}

fn components_by_key<'a>(
    root: &Path,
    project_root: &Path,
    shared: &'a CheckFactMap,
) -> HashMap<String, (PathBuf, &'a ComponentFacts)> {
    shared
        .ts
        .values()
        .filter_map(|facts| facts.react.as_ref())
        .flat_map(|react| react.components.iter())
        .map(|component| {
            let file = normalize_path(&no_mistakes_core::config::resolve(
                root,
                Path::new(&component.file),
            ));
            let key = component_key(&relative_slash_path(project_root, &file), &component.name);
            (key, (file, component))
        })
        .collect()
}

fn rendered_children<'a>(
    root: &'a Path,
    file: &'a Path,
    component: &'a ComponentFacts,
    resolver: &'a dyn ImportResolution,
) -> impl Iterator<Item = (PathBuf, &'a str)> {
    let relative = component.children.iter().map(|child| {
        let target = normalize_path(&no_mistakes_core::config::resolve(
            root,
            Path::new(&child.file),
        ));
        (target, child.name.as_str())
    });
    let rendered = component.rendered.iter().filter_map(move |child| {
        let target = match &child.specifier {
            Some(specifier) => normalize_path(&resolver.resolve(specifier, file)?),
            None => file.to_path_buf(),
        };
        Some((target, child.name.as_str()))
    });
    relative.chain(rendered)
}

pub(super) fn dynamic_or_mock_boundary_files(
    project_root: &Path,
    shared: &CheckFactMap,
    resolver: &dyn ImportResolution,
    demand: Option<&super::source_failures::SourceFailures<'_>>,
) -> HashSet<PathBuf> {
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment("storybook.dynamic_boundary.scans", 1);
    }
    let mut out = HashSet::new();
    for (file, facts) in &shared.ts {
        if !file.starts_with(project_root) {
            continue;
        }
        if let Some(demand) = demand {
            demand.require(file);
        }
        let Some(dynamic) = facts.dynamic_imports.as_ref() else {
            continue;
        };
        for specifier in dynamic
            .dynamic_imports
            .iter()
            .filter_map(|import| import.specifier.as_deref())
            .chain(dynamic.mock_specifiers.iter().map(String::as_str))
        {
            if let Some(target_path) = resolver.resolve(specifier, file) {
                let target_path = normalize_path(&target_path);
                if target_path.starts_with(project_root) {
                    out.insert(target_path);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
