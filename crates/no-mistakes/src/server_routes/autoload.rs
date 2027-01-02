use crate::server_routes::model::FileFactsMap;
use super::{relative_string, Diagnostic, FileFacts, Severity};
use crate::server_routes::{mounts::ResolvedMount, Framework};
#[path = "autoload/prefix.rs"]
mod prefix;
pub(super) use prefix::is_index;
use prefix::{directory_prefix, is_hook, plugin_enabled};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(in crate::server_routes) struct Modules<'a> {
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
    pub paths: &'a [PathBuf],
    pub lookup: &'a dyn crate::codebase::dependencies::graph::TsFactLookup,
}

pub(super) fn resolve(
    root: &Path,
    facts: &FileFactsMap,
    modules: Option<Modules<'_>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    mounts: &mut Vec<ResolvedMount>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Vec<(PathBuf, String)>> {
    let mut seeds = Vec::new();
    let registrations: Vec<_> = facts
        .iter()
        .flat_map(|(source, file)| file.autoloads.iter().map(move |load| (source, load)))
        .collect();
    if registrations.is_empty() {
        return seeds;
    }
    let (candidates, indexed) = group_candidates(
        facts,
        registrations.iter().map(|(_, load)| load.dir.as_deref()),
    );
    let (imported, opaque) = sibling_loads(&candidates, &indexed, modules, resolver);
    for (source, load) in registrations {
        let mut omitted = Vec::new();
        let mut affected_files = std::collections::BTreeSet::new();
        for &(path, child, folder) in &candidates[&load.dir.as_deref()] {
            // Keep opaque directory candidates inside this application.
            if path == source
                || (load.dir.is_none()
                    && source.parent().is_some_and(|base| !path.starts_with(base)))
            {
                continue;
            }
            let relative = load
                .dir
                .as_ref()
                .and_then(|dir| folder.strip_prefix(dir).ok());
            let enabled = plugin_enabled(child);
            let sibling = indexed.contains(folder) && !is_index(path);
            if sibling
                && (imported.contains(path) || opaque.contains(folder))
                && !is_hook(path)
                && enabled != Some(false)
            {
                affected_files.insert(relative_string(root, path));
                omitted.extend(child.plugin_receiver.iter().map(|key| (path.to_owned(), key.clone())));
            }
            let skipped = sibling || is_hook(path) || enabled == Some(false)
                || prefix::unsupported_extension(path, load);
            let prefix = load
                .options
                .as_ref()
                .filter(|_| !skipped && enabled.is_some())
                .and_then(|opts| directory_prefix(relative?, opts, child));

            for binding in super::plugins::bindings(child) {
                if child.bindings.get(binding).is_some_and(|b| {
                    !matches!(b.framework, Framework::Heuristic | Framework::Fastify)
                }) {
                    continue;
                }
                let selected = child
                    .plugin_receiver
                    .as_ref()
                    .is_none_or(|receiver| receiver == binding);
                let prefix = prefix.clone().filter(|_| selected);
                if !skipped
                    && prefix.is_none()
                    && (selected || !super::plugins::separate(child, binding))
                {
                    affected_files.insert(relative_string(root, path));
                    omitted.push((path.to_owned(), binding.clone()));
                }
                mounts.push(ResolvedMount {
                    parent_file: source.clone(),
                    parent: load.parent.clone(),
                    child_file: path.clone(),
                    child: binding.clone(),
                    prefix,
                    requires_parent: true,
                });
            }
        }
        if !affected_files.is_empty()
            || (!facts[source].evidence_only && (load.dir.is_none() || load.options.is_none()))
        {
            let mut message = String::from(Diagnostic::UNKNOWN_AUTOLOAD);
            if !affected_files.is_empty() {
                message.push_str(" Omitted files: ");
                message.push_str(
                    &affected_files
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
            seeds.push(omitted);
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                affected_files,
                file: relative_string(root, source),
                line: load.line,
                message,
            });
        }
    }
    seeds
}

fn sibling_loads<'a>(
    candidates: &Candidates<'_>,
    indexed: &HashSet<&Path>,
    modules: Option<Modules<'a>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> (HashSet<PathBuf>, HashSet<&'a Path>) {
    // Keep evidence from loading files outside the route filter.
    // Use the session's runtime imports, including side effects and re-exports.
    let mut imported = HashSet::new();
    let mut opaque = HashSet::new();
    if candidates.values().flatten().any(|(path, _, folder)| {
        indexed.contains(folder) && !is_index(path)
    }) {
        for (path, file) in modules.into_iter().flat_map(|m| m.paths.iter().filter_map(move |p| {
            m.lookup.get_ts_facts(p).map(|file| (p, file))
        })) {
            use crate::codebase::dependencies::extract::ImportKind;
            // The server extractor also records TypeScript import-equals bindings.
            let mut sources = HashSet::new();
            if let Some(routes) = &file.server_routes {
                sources.extend(routes.imports.iter().map(|i| i.source.as_str()));
            }
            for import in &file.imports {
                if matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve) {
                    continue;
                }
                if import.computed {
                    if let Some(folder) = path.parent() {
                        opaque.insert(folder);
                    }
                } else {
                    sources.insert(import.specifier.as_str());
                }
            }
            imported.extend(
                sources
                    .into_iter()
                    .filter_map(|source| resolver.resolve(source, path)),
            );
        }
    }
    (imported, opaque)
}

type Candidates<'a> = HashMap<Option<&'a Path>, Vec<(&'a PathBuf, &'a FileFacts, &'a Path)>>;

fn group_candidates<'a>(
    facts: &'a FileFactsMap,
    dirs: impl Iterator<Item = Option<&'a Path>>,
) -> (Candidates<'a>, HashSet<&'a Path>) {
    let mut candidates: HashMap<_, Vec<_>> = dirs.map(|dir| (dir, Vec::new())).collect();
    let mut indexed = HashSet::new();
    for (path, child) in facts {
        let Some(folder) = path.parent() else {
            continue;
        };
        if is_index(path) {
            indexed.insert(folder);
        }
        if child.routes.is_empty() && child.autoloads.is_empty() && child.plugin_mounts.is_empty() {
            continue;
        }
        for ancestor in folder.ancestors() {
            if let Some(group) = candidates.get_mut(&Some(ancestor)) {
                group.push((path, child, folder));
            }
        }
        if child.plugin_receiver.is_some() {
            if let Some(group) = candidates.get_mut(&None) {
                group.push((path, child, folder));
            }
        }
    }
    (candidates, indexed)
}
