use super::super::super::roots::Package;
use super::{BTreeMap, LangFactMap, NativeRouteFact, Urls};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Resolve include names in the configured module inventory. A module mounted
/// twice contributes both prefixes, never an extra top-level route.
pub(in crate::codebase::lang_frontends::python) fn mount(
    facts: &mut LangFactMap,
    mut urls: BTreeMap<PathBuf, Urls>,
    packages: &[Package],
) {
    let analyzed: BTreeSet<_> = urls
        .iter()
        .filter(|(_, conf)| conf.published)
        .map(|(path, _)| path.clone())
        .collect();
    for (path, conf) in &mut urls {
        for (prefix, name, line) in &conf.includes {
            if let Some(target) = resolve(facts, packages, path, name) {
                if !analyzed.contains(&target) {
                    conf.gaps.push((
                        *line,
                        format!("Unresolved Django include: {name} has no readable urlpatterns"),
                    ));
                }
                facts
                    .files
                    .get_mut(path)
                    .expect("parsed URL module")
                    .route_targets
                    .insert(target.clone());
                facts
                    .files
                    .get_mut(&target)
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

fn resolve(
    facts: &LangFactMap,
    packages: &[Package],
    path: &std::path::Path,
    name: &str,
) -> Option<PathBuf> {
    let own = packages
        .iter()
        .find(|p| Some(&p.name) == facts.files[path].package.as_ref())?;
    let mut candidates = own.find(facts, name, true);
    let top = name.split('.').next()?;
    if candidates.is_empty() && own.find(facts, top, true).is_empty() {
        candidates = packages
            .iter()
            .flat_map(|p| p.find(facts, name, false))
            .collect::<BTreeSet<_>>();
    }
    if candidates.len() != 1 {
        return None;
    }
    candidates.first().copied().cloned()
}
