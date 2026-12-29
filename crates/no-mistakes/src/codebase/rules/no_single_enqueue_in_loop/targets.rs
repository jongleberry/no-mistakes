use super::modules::ResolvedModules;
use super::options::Targets;
use crate::codebase::dependencies::graph::{
    DepGraph, ImportTarget, KnownCallTargetRef, ResolvedCallSite,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn matching_target(
    graph: &DepGraph,
    targets: &Targets,
    site: &ResolvedCallSite,
    resolved: &ResolvedModules,
) -> Option<String> {
    // A bulk alias of the same callable must not hide an explicit single.
    // Pattern matching below still excludes each configured bulk candidate.
    targets
        .single
        .iter()
        .find(|(module, export)| target_matches(graph, module, export, site, resolved))
        .map(|(module, export)| format!("{module}#{export}"))
        .or_else(|| matching_pattern(graph, targets, site, resolved))
}

fn matching_pattern(
    graph: &DepGraph,
    targets: &Targets,
    site: &ResolvedCallSite,
    resolved: &ResolvedModules,
) -> Option<String> {
    let single = targets.single_export_pattern.as_ref()?;
    if site.has_unknown_target() {
        return None;
    }
    let mut matches = site.targets().map(|candidate| {
        let KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } = candidate.target
        else {
            return None;
        };
        (single.is_match(export_path)
            && targets
                .bulk_export_pattern
                .as_ref()
                .is_none_or(|bulk| !bulk.is_match(export_path))
            && targets
                .module_globs
                .as_ref()
                .is_none_or(|globs| globs.is_match(specifier))
            && !targets.bulk.iter().any(|(module, export)| {
                exact_import(candidate.target, module, export)
                    || match resolved.local_files(&site.file, module) {
                        Some(files) => {
                            matches_enqueue_export(
                                graph,
                                &site.file,
                                files,
                                export,
                                candidate.target,
                                candidate.node.is_some(),
                            ) || graph.candidate_matches_file_export(
                                files.iter(),
                                export,
                                candidate,
                            )
                        }
                        None => graph.candidate_matches_module_export(module, export, candidate),
                    }
            }))
        .then_some((specifier, export_path))
    });
    let first = matches.next()??;
    if matches.len() == 0 {
        return Some(format!("{}#{}", first.0, first.1));
    }
    let mut identities = BTreeSet::from([first]);
    for identity in matches {
        identities.insert(identity?);
    }
    Some(
        identities
            .into_iter()
            .map(|(module, export)| format!("{module}#{export}"))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn target_matches(
    graph: &DepGraph,
    module: &str,
    export: &str,
    site: &ResolvedCallSite,
    resolved: &ResolvedModules,
) -> bool {
    // Canonical identity also reaches local callers of the exported function.
    if !site
        .targets()
        .all(|candidate| matches!(candidate.target, KnownCallTargetRef::ModuleExport { .. }))
    {
        return false;
    }
    let Some(files) = resolved.local_files(&site.file, module) else {
        return graph.matches_module_export(module, export, site);
    };
    super::modules::matches_resolved(files, export, site)
        || (!site.has_unknown_target()
            && !site.targets().is_empty()
            && site.targets().all(|candidate| {
                exact_import(candidate.target, module, export)
                    || graph.candidate_matches_file_export(files.iter(), export, candidate)
                    || matches_enqueue_export(
                        graph,
                        &site.file,
                        files,
                        export,
                        candidate.target,
                        candidate.node.is_some(),
                    )
            }))
}

// Factory results and external packages can retain only the import spelling.
fn exact_import(target: KnownCallTargetRef<'_>, module: &str, export: &str) -> bool {
    matches!(target, KnownCallTargetRef::ModuleExport { specifier, export_path, .. }
        if specifier == module && export_path == export)
}

// An inherited method's owner can differ from its receiver. Compare both
// exported receiver bindings without changing the graph's call target.
fn matches_enqueue_export(
    graph: &DepGraph,
    caller: &Path,
    files: &BTreeSet<PathBuf>,
    export: &str,
    target: KnownCallTargetRef<'_>,
    known_callable: bool,
) -> bool {
    if !known_callable {
        return super::modules::matches_resolved_candidate(files, export, target);
    }
    let KnownCallTargetRef::ModuleExport {
        specifier,
        export_path,
        ..
    } = target
    else {
        return false;
    };
    let (Some((class, method)), Some((receiver, member))) =
        (export.rsplit_once('.'), export_path.rsplit_once('.'))
    else {
        return false;
    };
    let Some(ImportTarget::File(import)) = graph
        .import_targets
        .get(caller)
        .and_then(|m| m.get(specifier))
    else {
        return false;
    };
    method == member
        && graph
            .file_export_binding(import, receiver)
            .is_some_and(|binding| {
                files
                    .iter()
                    .any(|path| graph.file_export_binding(path, class) == Some(binding))
            })
}
