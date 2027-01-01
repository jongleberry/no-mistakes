use super::{Edge, GraphEdgeBuildInputs, GraphFactDiagnostics, SourceStore};
use crate::codebase::ts_resolver::{config_inputs, resolve_extended_config};
use crate::codebase::workspace_resolution::{package_name_and_subpath, IndexedWorkspaceMap};
use std::path::{Path, PathBuf};

fn project_file(path: &Path) -> bool {
    !path
        .components()
        .any(|part| part.as_os_str() == "node_modules")
}

fn seed(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            (name.starts_with("tsconfig.") || name.starts_with("jsconfig."))
                && name.ends_with(".json")
        })
        && project_file(path)
}

pub(super) fn expand(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
    workspace: &IndexedWorkspaceMap,
    assets: &mut Vec<Edge>,
    diagnostics: &mut GraphFactDiagnostics,
) {
    if !inputs.plan.assets {
        return;
    }
    let pending = inputs
        .graph_files
        .all()
        .iter()
        .filter(|path| seed(path) && inputs.graph_files.contains_visible(path))
        .map(|path| (path.clone(), ()))
        .collect();
    super::nested_assets::expand(
        inputs,
        assets,
        &mut diagnostics.config_input_gaps,
        pending,
        |path| config_inputs(inputs.tsconfig_catalog, path, sources),
        |path, (), facts| {
            let mut targets = Vec::new();
            let mut gaps = Vec::new();
            let facts = match facts {
                Ok(facts) => facts,
                Err(error) => return (targets, vec![error]),
            };
            for (raw, resolved) in facts {
                let target = resolved.or_else(|| workspace_base(workspace, &raw));
                match target {
                    Some(base) if !project_file(&base) => {}
                    Some(base) if inputs.graph_files.contains_visible(&base) => targets.push(base),
                    Some(base) if base.is_file() => {}
                    _ => gaps.push(format!("{} cannot resolve extends '{raw}'", path.display())),
                }
            }
            (targets, gaps)
        },
        |_| true,
    );
}

fn workspace_base(workspace: &IndexedWorkspaceMap, raw: &str) -> Option<PathBuf> {
    let (name, subpath) = package_name_and_subpath(raw)?;
    let package = workspace.package_by_name(&name)?;
    Some(resolve_extended_config(
        &package.dir,
        subpath.as_deref().unwrap_or("./tsconfig.json"),
    ))
}
