//! Resolve names from parsed imports. Package and build filters constrain
//! destination files. Traversed links can lie outside the frontend's file set.
use super::{push_file_edges, Edge, EdgeKind, LangFactMap, LinkedInputs, PathInterner};
use crate::codebase::lang_frontends::CollectedLangFacts;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn emit(
    files: &super::GraphFiles,
    facts: &CollectedLangFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let Some(links) = files.import_links() else { return };
    // Retargeting a directory affects planning, but the directory itself
    // is not a module imported by an ordinary query.
    let track_links = files.linked_inputs.is_some();
    linked_python::emit(links, &facts.python, edges, interner, track_links);
    for (language, kind) in [
        (&facts.ruby, EdgeKind::RubyRequire),
        (&facts.dart, EdgeKind::DartImport),
        (&facts.elixir, EdgeKind::ElixirImport),
    ] {
        for file in language.files.values() {
            let mut probe = |path: &Path| {
                let (mut targets, followed) = links.matched_projection(path, |target| {
                    language.files.contains_key(target)
                });
                if track_links {
                    targets.extend(followed);
                }
                if kind == EdgeKind::RubyRequire && language.files.contains_key(path) {
                    targets.push(path.to_owned());
                }
                if !targets.is_empty() {
                    push_file_edges(edges, &file.path, &targets, kind, interner);
                }
            };
            if let Some(loads) = language.unresolved_loads.get(&file.path) {
                for path in loads {
                    probe(path);
                }
            }
            if let Some(package) = &file.package {
                for name in &file.imports {
                    probe_import(links, language, kind, package, name, &mut probe);
                }
            }
        }
    }
    go(links, &facts.go, edges, interner, track_links);
}

fn probe_import(
    links: &LinkedInputs,
    facts: &LangFactMap,
    kind: EdgeKind,
    package: &str,
    name: &str,
    probe: &mut impl FnMut(&Path),
) {
    let package_path = || {
        crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            &links.root,
            package,
        ))
    };
    match kind {
        EdgeKind::RubyRequire => {
            let rel_rb = format!("{}.rb", name.trim_end_matches(".rb"));
            let own_probe = crate::codebase::ts_resolver::normalize_path(
                &RepoPath::resolve_os_path(&package_path(), &rel_rb),
            );
            if facts.files.contains_key(&own_probe) {
                return;
            }
            probe(&own_probe);
            if links
                .project_targets(&own_probe)
                .into_iter()
                .any(|target| facts.files.contains_key(&target))
            {
                return;
            }
            let mut matched_dests = Vec::new();
            let mut matched_probe = None;
            for other in facts.files_by_package.keys() {
                if other == package {
                    continue;
                }
                let root = crate::codebase::ts_resolver::normalize_path(
                    &RepoPath::resolve_os_path(&links.root, other),
                );
                let candidate = RepoPath::resolve_os_path(&root, &rel_rb);
                if let Some(dest) = links
                    .project(&candidate)
                    .filter(|target| facts.files.contains_key(target))
                {
                    if !matched_dests.contains(&dest) {
                        matched_dests.push(dest);
                        matched_probe = Some(candidate);
                    }
                }
            }
            if matched_dests.len() == 1 {
                if let Some(candidate) = matched_probe {
                    probe(&candidate);
                }
            }
        }
        EdgeKind::DartImport => {
            if let Some((owner, path)) = name
                .strip_prefix("package:")
                .and_then(|uri| uri.split_once('/'))
            {
                for root in facts.import_roots.get(owner).into_iter().flatten() {
                    probe(&RepoPath::resolve_os_path(root, path));
                }
            } else {
                probe(&package_path().join(name));
            }
        }
        _ => {}
    }
}

#[path = "linked_python.rs"]
mod linked_python;

// A Go import names a directory, so index the prepared package members by folder.
fn go(links: &LinkedInputs, facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner, track_links: bool) {
    let mut members: crate::fx::FxHashMap<&Path, Vec<&PathBuf>> = Default::default();
    for path in facts.files.keys() {
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.go"))
        {
            continue;
        }
        if let Some(dir) = path.parent() {
            members.entry(dir).or_default().push(path);
        }
    }
    for file in facts.files.values() {
        for import in &file.imports {
            let mut probe = |dir: &Path| {
                let Some(target) = links.project_walk(dir, false, |link| {
                    if track_links {
                        push_file_edges(edges, &file.path, [&link.to_owned()], EdgeKind::GoImport, interner);
                    }
                }).pop() else {
                    return;
                };
                if let Some(paths) = members.get(target.as_path()) {
                    push_file_edges(
                        edges,
                        &file.path,
                        paths.iter().copied(),
                        EdgeKind::GoImport,
                        interner,
                    );
                }
            };
            go_directories(facts, import, &mut probe);
        }
    }
}

fn go_directories(facts: &LangFactMap, import: &str, probe: &mut impl FnMut(&Path)) {
    // Use the longest configured module prefix. Without a manifest Go's
    // existing resolver matches folder suffixes instead.
    for (i, _) in import.rmatch_indices('/') {
        if let Some(roots) = facts.import_roots.get(&import[..i]) {
            for root in roots {
                probe(&RepoPath::resolve_os_path(root, &import[i + 1..]));
            }
            return;
        }
    }
    for root in facts.import_roots.get("").into_iter().flatten() {
        probe(&RepoPath::resolve_os_path(root, import));
        for (i, _) in import.match_indices('/') {
            probe(&RepoPath::resolve_os_path(root, &import[i + 1..]));
        }
    }
}
