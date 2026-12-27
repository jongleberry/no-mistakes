use super::{BTreeMap, LangFactMap, NativeRouteFact, Urls};
use crate::codebase::lang_frontends::module_from_path;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Resolve include names in the configured module inventory. A module mounted
/// twice contributes both prefixes, never an extra top-level route.
pub(crate) fn mount(
    facts: &mut LangFactMap,
    mut urls: BTreeMap<PathBuf, Urls>,
    roots: &[PathBuf],
    repository: &std::path::Path,
) {
    let mut modules = BTreeMap::<String, BTreeSet<PathBuf>>::new();
    for path in urls.keys() {
        if let Some(name) = module_from_path(repository, path) {
            modules.entry(name).or_default().insert(path.clone());
        }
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
                facts
                    .files
                    .get_mut(*target)
                    .expect("included URL module")
                    .route_parents
                    .push((path.clone(), prefix.clone(), *line));
            } else {
                conf.gaps
                    .push((*line, format!("Unresolved Django include: {name}")));
            }
        }
    }
    for (path, conf) in urls {
        let file = facts.files.get_mut(&path).expect("parsed URL module");
        file.route_diagnostics = conf.gaps;
        // Decorator endpoints on a mixed module do not belong to urlpatterns.
        if !conf.routes.is_empty() {
            file.routes.extend(
                file.route_handlers
                    .iter()
                    .map(|(path, handler)| NativeRouteFact {
                        path: path.clone(),
                        handler: handler.clone(),
                        method: "*".into(),
                        line: 0,
                        implicit_head: false,
                    }),
            );
        }
        for route in conf.routes {
            file.route_handlers
                .push((route.path.clone(), route.handler.clone()));
            file.routes.push(route);
        }
    }
}
