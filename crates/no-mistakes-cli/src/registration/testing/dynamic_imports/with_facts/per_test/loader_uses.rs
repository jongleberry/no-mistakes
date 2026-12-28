use super::super::super::{
    ast,
    runtime::{runtime_deps_excluding_mocks, Runtime},
};
use super::loader_relevance::ResolvedLoader;
use super::{DepGraph, HashSet, Path, PathBuf};
type Positions = Vec<Vec<u32>>;

#[derive(Clone)]
pub(in super::super) struct LoaderUse {
    pub(in super::super) source: PathBuf,
    pub(in super::super) specifier: String,
    pub(in super::super) name: String,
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
                initializer: false,
                timing_uncertain: false,
            })
        })
        .collect()
}

pub(super) struct Uses {
    pub(super) coverage: std::collections::HashMap<PathBuf, Positions>,
}

pub(super) fn collect(
    graph: &DepGraph,
    runtime: Runtime<'_>,
    visible_files: &no_mistakes_core::fx::PathSet,
    file: &Path,
    mocks: &HashSet<PathBuf>,
    uses: &std::collections::BTreeMap<String, Positions>,
) -> Uses {
    let mut coverage = std::collections::HashMap::<PathBuf, Vec<Vec<u32>>>::new();
    for (specifier, offsets) in uses {
        let Some(loader) = graph.resolved_import_file(file, specifier) else {
            continue;
        };
        let dependencies = runtime_deps_excluding_mocks(
            graph,
            runtime,
            loader.to_path_buf(),
            Some(visible_files),
            mocks,
        );
        for path in std::iter::once(loader.to_owned()).chain(dependencies) {
            coverage.entry(path).or_default().extend_from_slice(offsets);
        }
    }
    Uses { coverage }
}

pub(super) fn invocations(
    graph: &DepGraph,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    visible_files: &no_mistakes_core::fx::PathSet,
    mocks: &HashSet<PathBuf>,
    calls: &[LoaderUse],
) -> HashSet<PathBuf> {
    let mut invoked = HashSet::new();
    for call in calls {
        invoked.extend(
            resolve_use(graph, shared, visible_files, mocks, call)
                .into_iter()
                .filter(|loader| super::loader_relevance::loader_relevant(shared, loader))
                .map(|loader| loader.file),
        );
    }
    invoked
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
