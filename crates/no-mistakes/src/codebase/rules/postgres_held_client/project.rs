use super::project_calls::{project_arg_expr, project_call_sites};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::{ImportedBindingKind, InvocationKind};
use crate::codebase::dependencies::graph::{
    DepGraph, ImportTarget, ResolvedCallSite, ResolvedCallTarget, TsFactLookup,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{
    ArgExpr, ExportBinding, FileId, FileProjection, ImportBinding, ImportKind, LocalAlias,
    ModuleConstruct, ParamDecl, ProjectProjection,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) struct ProjectedGraph {
    pub(super) project: ProjectProjection,
    path_to_id: FxHashMap<PathBuf, FileId>,
}

impl ProjectedGraph {
    pub(super) fn file_id(&self, path: &Path) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }
}

pub(super) fn project_graph(
    root: &Path,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> ProjectedGraph {
    let mut paths: Vec<PathBuf> = facts
        .graph_file_universe()
        .iter()
        .map(|path| normalize_path(path))
        .collect();
    paths.sort();
    paths.dedup();
    let path_to_id: FxHashMap<PathBuf, FileId> = paths
        .iter()
        .enumerate()
        .map(|(idx, path)| (path.clone(), FileId(idx as u32)))
        .collect();
    let files: Vec<FileProjection> = paths
        .par_iter()
        .map(|path| project_file(root, path, graph, facts, &path_to_id))
        .collect();
    ProjectedGraph {
        project: ProjectProjection { files },
        path_to_id,
    }
}

fn project_file(
    root: &Path,
    file: &Path,
    graph: &DepGraph,
    facts: &CheckFactMap,
    path_to_id: &FxHashMap<PathBuf, FileId>,
) -> FileProjection {
    let rel = relative_slash_path(root, file);
    let Some(tf) = facts
        .get_ts_facts(file)
        .filter(|f| f.parse_error.is_none() && f.operational_error.is_none())
    else {
        return FileProjection {
            path: rel,
            ..Default::default()
        };
    };
    let flow = &tf.value_flow;
    let file_targets = graph.import_targets.get(file);
    let resolve_spec = |specifier: &str| -> Option<FileId> {
        let ImportTarget::File(target) = file_targets?.get(specifier)? else {
            return None;
        };
        path_to_id.get(target).copied()
    };

    let imports = tf
        .imported_bindings
        .iter()
        .chain(flow.commonjs_imported_bindings.iter())
        .filter(|b| !b.is_type_only)
        .map(|b| {
            let kind = match b.kind {
                ImportedBindingKind::Named => ImportKind::Named,
                ImportedBindingKind::Default => ImportKind::Default,
                ImportedBindingKind::Namespace => ImportKind::Namespace,
            };
            (
                b.local.clone(),
                ImportBinding {
                    target_file: resolve_spec(&b.specifier),
                    specifier: b.specifier.clone(),
                    imported: b.imported.clone(),
                    kind,
                },
            )
        })
        .collect();

    let exports = tf
        .exported_bindings
        .iter()
        .map(|e| ExportBinding {
            exported: e.exported.clone(),
            local: e.local.clone(),
            reexport_file: e.specifier.as_deref().and_then(&resolve_spec),
            reexport_specifier: e.specifier.clone(),
        })
        .collect();

    let star_reexports = tf
        .star_reexport_specifiers
        .iter()
        .filter_map(|spec| resolve_spec(spec))
        .collect();

    let module_callables = tf
        .callable_bindings
        .iter()
        .filter(|(scope, _, _)| *scope == 0)
        .map(|(_, name, id)| (name.clone(), id.0))
        .collect();

    let sites = graph.call_sites_in_file(file);
    let construct_sites: FxHashMap<u32, &ResolvedCallSite> = sites
        .iter()
        .filter(|site| site.invocation == InvocationKind::Construct)
        .map(|site| (site.offset, site))
        .collect();

    let mut module_constructs = Vec::new();
    for ((scope, name), &(start, _end)) in &flow.held_client.binding_constructs {
        if *scope != 0 {
            continue;
        }
        let Some(site) = construct_sites.get(&start) else {
            continue;
        };
        if let ResolvedCallTarget::ModuleExport {
            specifier,
            export_path,
            ..
        } = &site.target
        {
            module_constructs.push(ModuleConstruct {
                name: name.clone(),
                offset: start,
                specifier: specifier.clone(),
                export_path: export_path.clone(),
                target_file: resolve_spec(specifier),
            });
        }
    }

    let parameters = flow
        .parameters
        .iter()
        .filter(|p| p.projection.is_empty() && p.invalidated_at.is_none())
        .map(|p| ParamDecl {
            owner: p.owner.0,
            index: p.index,
            scope: p.scope,
            name: p.name.clone(),
        })
        .collect();

    let local_aliases = flow
        .bindings
        .iter()
        .filter(|b| b.immutable && b.invalidated_at.is_none())
        .filter_map(|b| {
            let target = project_arg_expr(&b.value);
            (!matches!(target, ArgExpr::Unknown)).then(|| LocalAlias {
                scope: b.scope,
                name: b.name.clone(),
                target,
            })
        })
        .collect();

    let call_sites = project_call_sites(file, sites, flow, graph, path_to_id, facts);

    FileProjection {
        path: rel,
        imports,
        exports,
        star_reexports,
        module_callables,
        module_constructs,
        parameters,
        local_aliases,
        generator_callables: flow.generator_callables.iter().map(|id| id.0).collect(),
        call_sites,
    }
}
