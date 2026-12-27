use super::project_calls::{project_arg_expr, project_call_sites};
use super::project_facts::{
    construct_sites_by_offset, project_binding_constructs, project_callable_returns,
    project_closure_guards, project_held_checkouts,
};
use super::project_fields::{apply_field_calls, project_class_fields, project_field_writes};
use super::project_types::{
    assigned_names, keeps_value, project_exports, project_imports, project_typed_parameters,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget, TsFactLookup};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{
    ArgExpr, FileId, FileProjection, LocalAlias, ParamDecl, ProjectProjection,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod demand;

pub(in crate::codebase::rules) struct ProjectedGraph {
    pub(in crate::codebase::rules) project: ProjectProjection,
    path_to_id: FxHashMap<PathBuf, FileId>,
}

impl ProjectedGraph {
    pub(in crate::codebase::rules) fn file_id(&self, path: &Path) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }
}

pub(in crate::codebase::rules) fn project_graph(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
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
    let calls = demand::call_files(root, config, &paths, &path_to_id, graph);
    let files: Vec<FileProjection> = paths
        .par_iter()
        .enumerate()
        .map(|(i, path)| {
            let needed = calls.as_ref().is_none_or(|files| files[i]);
            project_file(root, path, graph, facts, &path_to_id, needed)
        })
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
    needs_calls: bool,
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

    let bindings = tf
        .imported_bindings
        .iter()
        .chain(flow.commonjs_imported_bindings.iter());
    let imports = project_imports(bindings.clone().filter(|b| !b.is_type_only), &resolve_spec);
    let type_imports = project_imports(bindings.filter(|b| b.is_type_only), &resolve_spec);
    let exports = project_exports(&tf.exported_bindings, &flow.type_exports, &resolve_spec);

    let star_reexports = tf
        .star_reexport_specifiers
        .iter()
        .filter_map(|s| resolve_spec(s))
        .collect();
    let star_packages = tf
        .star_reexport_specifiers
        .iter()
        .filter(|s| resolve_spec(s).is_none())
        .cloned()
        .collect();
    let mut module_callables = FxHashMap::default();
    let mut scoped_callables = FxHashMap::default();
    for (scope, name, id) in &tf.callable_bindings {
        let bindings = if *scope == 0 {
            &mut module_callables
        } else {
            scoped_callables.entry(*scope).or_default()
        };
        bindings.insert(name.clone(), id.0);
    }
    if let Some((id, _)) = tf.callable_scope_ids.iter().find(|(_, n)| n == "default") {
        module_callables.entry("default".to_owned()).or_insert(id.0);
    }
    let sites = graph.call_sites_in_file(file);
    let construct_sites = construct_sites_by_offset(sites);
    let binding_constructs =
        project_binding_constructs(flow, &imports, &module_callables, &construct_sites, &resolve_spec);
    let callable_returns = project_callable_returns(flow, &construct_sites, &resolve_spec);
    let held_checkouts = project_held_checkouts(flow);
    let closure_guards = project_closure_guards(flow);

    let assigned = assigned_names(flow);
    let parameters = flow
        .parameters
        .iter()
        .filter(|p| p.projection.is_empty() && !assigned.contains(&(p.scope, p.name.as_str())))
        .map(|p| ParamDecl {
            owner: p.owner.0,
            index: p.index,
            scope: p.scope,
            name: p.name.clone(),
        })
        .collect();

    let (mut local_aliases, mut written_aliases) = (Vec::new(), Vec::new());
    for binding in flow.bindings.iter().filter(|b| keeps_value(b)) {
        let target = project_arg_expr(&binding.value);
        if matches!(target, ArgExpr::Unknown) {
            continue;
        }
        let aliases = if binding.invalidated_at.is_none() {
            &mut local_aliases
        } else {
            &mut written_aliases
        };
        aliases.push(LocalAlias {
            scope: binding.scope,
            name: binding.name.clone(),
            target,
        });
    }

    let class_fields = project_class_fields(flow, &construct_sites, &resolve_spec);
    // Keep the full module inventory for configured package and export lookup.
    let mut call_sites = Vec::new();
    if needs_calls {
        call_sites = project_call_sites(file, sites, flow, graph, path_to_id, facts);
        apply_field_calls(flow, &mut call_sites);
    }

    FileProjection {
        path: rel,
        imports,
        exports,
        star_reexports,
        star_packages,
        scoped_callables,
        module_callables,
        binding_constructs,
        callable_returns,
        held_checkouts,
        closure_guards,
        parameters,
        local_aliases,
        written_aliases,
        typed_parameters: project_typed_parameters(flow, &assigned),
        type_imports,
        class_fields,
        field_writes: project_field_writes(flow),
        reassigned: flow.held_client.reassigned.iter().map(|id| id.0).collect(),
        generator_callables: flow.generator_callables.iter().map(|id| id.0).collect(),
        detached_results: flow.held_client.detached_results.clone(),
        first_suspension: flow
            .held_client
            .first_suspension
            .iter()
            .map(|(id, end)| (id.0, *end))
            .collect(),
        call_sites,
    }
}
