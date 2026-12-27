use super::{BTreeMap, LangFactMap, NativeRouteFact, Urls};
use crate::codebase::lang_frontends::module_from_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type Parents = BTreeMap<PathBuf, Vec<(PathBuf, String)>>;

/// Resolve include names in the configured module inventory. A module mounted
/// twice contributes both prefixes, never an extra top-level route.
pub(crate) fn mount(facts: &mut LangFactMap, mut urls: BTreeMap<PathBuf, Urls>, roots: &[PathBuf]) {
    let mut modules = BTreeMap::<String, BTreeSet<PathBuf>>::new();
    for path in urls.keys() {
        for root in roots.iter().filter(|r| path.starts_with(r)) {
            // A configured package directory can itself be the first import component.
            let init = no_mistakes_invocation::RepoPath::resolve_os_path(root, "__init__.py");
            if facts.files.contains_key(&init) {
                if let Some(name) = root.parent().and_then(|base| module_from_path(base, path)) {
                    modules.entry(name).or_default().insert(path.clone());
                }
            }
            for base in [
                root.clone(),
                no_mistakes_invocation::RepoPath::resolve_os_path(root, "src"),
            ] {
                if let Some(name) = module_from_path(&base, path) {
                    modules.entry(name).or_default().insert(path.clone());
                }
            }
        }
        if let Some(name) = &facts.files[path].module {
            modules
                .entry(name.clone())
                .or_default()
                .insert(path.clone());
        }
    }
    let mut parents = Parents::new();
    for (path, conf) in &mut urls {
        for (prefix, name, line) in &conf.includes {
            let targets = modules.get(name);
            let candidates = targets
                .into_iter()
                .flatten()
                .filter(|p| {
                    targets.is_some_and(|paths| paths.len() == 1)
                        || facts.files[*p].package == facts.files[path].package
                })
                .collect::<Vec<_>>();
            if let [target] = candidates.as_slice() {
                facts
                    .files
                    .get_mut(path)
                    .expect("parsed URL module")
                    .route_targets
                    .insert((*target).clone());
                parents
                    .entry((*target).clone())
                    .or_default()
                    .push((path.clone(), prefix.clone()));
            } else {
                conf.gaps
                    .push((*line, format!("Unresolved Django include: {name}")));
            }
        }
    }
    for (path, mut conf) in urls {
        let file = facts.files.get_mut(&path).expect("parsed URL module");
        let prefixes = prefixes(&path, &parents, &mut conf);
        file.route_diagnostics = conf.gaps;
        for prefix in prefixes {
            for route in &conf.routes {
                let full = format!("{prefix}{}", route.path);
                file.route_handlers
                    .push((full.clone(), route.handler.clone()));
                file.routes.push(NativeRouteFact {
                    path: full,
                    ..route.clone()
                });
            }
        }
    }
}

fn prefixes(path: &Path, parents: &Parents, conf: &mut Urls) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    let mut pending = vec![(path, String::new(), BTreeSet::new())];
    while let Some((node, suffix, mut seen)) = pending.pop() {
        if !seen.insert(node) {
            let line = conf.includes.first().map_or(1, |item| item.2);
            conf.gaps
                .push((line, "Unresolved cyclic Django include".into()));
            continue;
        }
        if let Some(mounts) = parents.get(node) {
            for (parent, prefix) in mounts {
                pending.push((parent.as_path(), format!("{prefix}{suffix}"), seen.clone()));
            }
        } else {
            result.insert(suffix);
        }
    }
    result
}
