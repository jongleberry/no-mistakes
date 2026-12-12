use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{
    DepGraph, ImportTarget, KnownCallTargetRef, ResolvedCallSite,
};
use crate::codebase::ts_resolver::{
    normalize_path, ImportResolution, ScopedImportResolver, TsConfigCatalog,
    WorkspaceFallbackResolver,
};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) struct ModuleCatalog<'a> {
    pub catalog: &'a TsConfigCatalog,
    pub sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
}

pub(crate) fn module_catalog<'a>(
    catalog: Option<&'a TsConfigCatalog>,
    sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
) -> Option<ModuleCatalog<'a>> {
    catalog.map(|catalog| ModuleCatalog {
        catalog,
        sources,
        session,
    })
}

type ModuleFiles = BTreeMap<String, BTreeSet<PathBuf>>;

#[derive(Default)]
pub(in crate::codebase::rules) struct ResolvedModules {
    pub(in crate::codebase::rules) scopes: BTreeMap<PathBuf, Option<usize>>,
    pub(in crate::codebase::rules) scoped: BTreeMap<Option<usize>, ModuleFiles>,
    pub(in crate::codebase::rules) files: BTreeMap<String, BTreeSet<PathBuf>>,
}

impl ResolvedModules {
    pub(super) fn empty() -> Self {
        Self::default()
    }

    pub(super) fn local_files(&self, file: &Path, module: &str) -> Option<&BTreeSet<PathBuf>> {
        let files = self.files(module)?;
        if files.is_empty() {
            return None;
        }
        // A relative selector can name a producer outside the caller's project.
        if matches!(module, "." | "..") || module.starts_with("./") || module.starts_with("../") {
            return Some(files);
        }
        let scope = self.scopes.get(&normalize_path(file))?;
        self.scoped.get(scope)?.get(module)
    }

    pub(in crate::codebase::rules) fn files(&self, module: &str) -> Option<&BTreeSet<PathBuf>> {
        self.files.get(module)
    }
}

pub(in crate::codebase::rules) fn resolve_modules(
    root: &Path,
    modules: impl IntoIterator<Item = String>,
    facts: &CheckFactMap,
    catalog: Option<ModuleCatalog<'_>>,
) -> Result<ResolvedModules> {
    let Some(catalog) = catalog else {
        return Ok(ResolvedModules::empty());
    };
    let modules: BTreeSet<String> = modules.into_iter().collect();
    if modules.is_empty() {
        return Ok(ResolvedModules::empty());
    }
    let visible = facts
        .graph_file_universe()
        .iter()
        .map(|path| normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::from_lookup(
        catalog.catalog,
        &visible,
        catalog
            .session
            .map(|session| session as &dyn crate::codebase::ts_resolver::ResolverSession),
    );
    let workspace = match catalog.sources {
        Some(sources) => {
            crate::codebase::package_analysis::load_indexed_from_source_store(root, sources)?
        }
        None => IndexedWorkspaceMap::default(),
    };
    let fallback = WorkspaceFallbackResolver::new(&resolver, &workspace, &visible);
    Ok(resolved_files(&fallback, catalog.catalog, &modules, facts))
}

fn resolved_files(
    resolver: &dyn ImportResolution,
    catalog: &TsConfigCatalog,
    modules: &BTreeSet<String>,
    facts: &CheckFactMap,
) -> ResolvedModules {
    let mut result = ResolvedModules::empty();
    let mut seen = BTreeSet::new();
    for file in facts.graph_file_universe() {
        let file = normalize_path(file);
        let Some(dir) = file.parent() else {
            continue;
        };
        let scope = catalog.resolver_scope_index_for(&file);
        result.scopes.insert(file.clone(), scope);
        if !seen.insert((dir.to_path_buf(), scope)) {
            continue;
        }
        let local = result.scoped.entry(scope).or_default();
        for module in modules {
            let files = result.files.entry(module.clone()).or_default();
            let scoped = local.entry(module.clone()).or_default();
            if let Some(path) = resolver.resolve(module, &file) {
                let path = normalize_path(&path);
                files.insert(path.clone());
                scoped.insert(path);
            }
        }
    }
    result
}

pub(in crate::codebase::rules) fn matches_resolved(
    files: &BTreeSet<PathBuf>,
    export: &str,
    site: &ResolvedCallSite,
) -> bool {
    if files.is_empty() || site.has_unknown_target() || site.targets().is_empty() {
        return false;
    }
    site.targets().all(|candidate| {
        candidate.node.is_none() && matches_resolved_candidate(files, export, candidate.target)
    })
}

// An inherited method's owner can differ from its receiver. Compare both
// exported receiver bindings without changing the graph's call target.
pub(super) fn matches_enqueue_export(
    graph: &DepGraph,
    caller: &Path,
    files: &BTreeSet<PathBuf>,
    export: &str,
    target: KnownCallTargetRef<'_>,
    known_callable: bool,
) -> bool {
    if !known_callable {
        return matches_resolved_candidate(files, export, target);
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

pub(in crate::codebase::rules) fn matches_resolved_candidate(
    files: &BTreeSet<PathBuf>,
    export: &str,
    target: KnownCallTargetRef<'_>,
) -> bool {
    matches!(target, KnownCallTargetRef::ModuleExport {
        export_path,
        repository_target: Some((file, _)),
        ..
    } if export_path == export && files.contains(&normalize_path(file)))
}
