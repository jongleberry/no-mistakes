use crate::extract::FileFacts;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn resolve_value_origin<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    export: &str,
) -> Option<PathBuf> {
    resolve(facts, resolver, remapper, path, export, &mut HashSet::new())
}

fn follow<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    specifier: &str,
    export: &str,
    visited: &mut HashSet<(PathBuf, String)>,
) -> Option<PathBuf> {
    let next = resolver
        .resolve(specifier, path)
        .and_then(|next| remapper.remap(&next))?;
    resolve(facts, resolver, remapper, &next, export, visited)
}

fn resolve<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    export: &str,
    visited: &mut HashSet<(PathBuf, String)>,
) -> Option<PathBuf> {
    if !visited.insert((path.to_path_buf(), export.to_string())) {
        return None;
    }
    let file = facts.get(path)?;
    if file.exported_values.contains(export) {
        return Some(path.to_path_buf());
    }
    if let Some((specifier, imported)) = file.export_from.get(export) {
        return follow(
            facts, resolver, remapper, path, specifier, imported, visited,
        );
    }
    if let Some((_, local)) = file
        .reexports
        .iter()
        .find(|(exported, _)| exported == export)
    {
        if let Some((specifier, imported)) = file.string_imports.get(local) {
            return follow(
                facts, resolver, remapper, path, specifier, imported, visited,
            );
        }
        return Some(path.to_path_buf());
    }
    let mut matched = None;
    for specifier in &file.star_exports {
        let mut branch = visited.clone();
        let Some(origin) = follow(
            facts,
            resolver,
            remapper,
            path,
            specifier,
            export,
            &mut branch,
        ) else {
            continue;
        };
        if matched.as_ref().is_some_and(|previous| *previous != origin) {
            return None;
        }
        visited.extend(branch);
        matched = Some(origin);
    }
    matched
}
