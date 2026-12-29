use super::super::super::ast;
use super::loader_relevance::ResolvedLoader;
use super::{DepGraph, HashSet, Path, PathBuf};

#[derive(Clone)]
pub(in super::super) struct LoaderUse {
    pub(in super::super) source: PathBuf,
    pub(in super::super) specifier: String,
    pub(in super::super) name: String,
    pub(super) positions: Vec<Vec<u32>>,
    pub(super) member: Option<String>,
    pub(in super::super) initializer: bool,
    pub(in super::super) timing_uncertain: bool,
}

pub(super) fn test_file(file: &Path, facts: &ast::TestFacts) -> Vec<LoaderUse> {
    facts
        .bun
        .loader_calls
        .iter()
        .flat_map(|(specifier, calls)| {
            calls.iter().map(|call| LoaderUse {
                source: file.to_path_buf(),
                specifier: specifier.clone(),
                name: call.name.clone(),
                member: call.member.clone(),
                positions: call.positions.clone(),
                initializer: false,
                timing_uncertain: false,
            })
        })
        .collect()
}

pub(super) type Load = (PathBuf, u32);

// Only narrow a call when an import belongs exclusively to a known binding.
// Escaped namespaces and unresolved exports retain every candidate.
pub(super) fn loads(shared: &super::CheckFactMap, loader: &ResolvedLoader) -> Vec<Load> {
    let Some(facts) = shared
        .ts
        .get(&loader.file)
        .and_then(|ts| ts.dynamic_imports.as_ref())
    else {
        return Vec::new();
    };
    if !super::loader_relevance::loader_relevant(shared, loader) {
        return Vec::new();
    }
    facts
        .dynamic_imports
        .iter()
        .filter(|import| {
            let owner = facts.bun.isolated_exports.get(&import.offset);
            !matches!((&loader.local, owner), (Some(local),Some(name)) if local != name)
        })
        .map(|import| (loader.file.clone(), import.offset))
        .collect()
}

pub(super) fn resolve_use(
    graph: &DepGraph,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    visible_files: &no_mistakes_core::fx::PathSet,
    mocks: &HashSet<PathBuf>,
    call: &LoaderUse,
) -> Vec<ResolvedLoader> {
    let Some(loader) = graph.resolved_import_file(&call.source, &call.specifier) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut resolved = exported_loader(graph, shared, loader, &call.name, &mut seen);
    // A star re-export can miss the name while another branch supplies it.
    if resolved.is_empty() {
        resolved.push(unresolved(loader));
    }
    resolved
        .into_iter()
        .filter(|loader| visible_files.contains(&loader.file) && !mocks.contains(&loader.file))
        .collect()
}

fn exported_loader(
    graph: &DepGraph,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    file: &Path,
    name: &str,
    seen: &mut HashSet<(PathBuf, String)>,
) -> Vec<ResolvedLoader> {
    if !seen.insert((file.to_path_buf(), name.to_string())) {
        return Vec::new();
    }
    let Some(facts) = shared.ts.get(file) else {
        return vec![unresolved(file)];
    };
    let facts = &facts.ts;
    let mut resolved = Vec::new();
    let mut exact = false;
    for export in facts
        .exported_bindings
        .iter()
        .filter(|export| name == "*" || export.exported == name)
    {
        exact = true;
        if let Some(specifier) = &export.specifier {
            if let Some(target) = graph.resolved_import_file(file, specifier) {
                resolved.extend(exported_loader(graph, shared, target, &export.local, seen));
            }
            continue;
        }
        let imported = facts
            .imported_bindings
            .iter()
            .find(|binding| binding.local == export.local);
        if let Some(imported) = imported {
            if let Some(target) = graph.resolved_import_file(file, &imported.specifier) {
                resolved.extend(exported_loader(
                    graph,
                    shared,
                    target,
                    &imported.imported,
                    seen,
                ));
                continue;
            }
        }
        resolved.push(ResolvedLoader {
            file: file.to_path_buf(),
            local: Some(export.local.clone()),
        });
    }
    if !exact || name == "*" {
        for specifier in &facts.star_reexport_specifiers {
            if let Some(target) = graph.resolved_import_file(file, specifier) {
                resolved.extend(exported_loader(graph, shared, target, name, seen));
            }
        }
    }
    resolved.sort_by(|a, b| (&a.file, &a.local).cmp(&(&b.file, &b.local)));
    resolved.dedup();
    resolved
}

fn unresolved(file: &Path) -> ResolvedLoader {
    ResolvedLoader {
        file: file.to_path_buf(),
        local: None,
    }
}
