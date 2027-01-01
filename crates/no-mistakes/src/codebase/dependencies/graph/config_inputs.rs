use super::{Edge, GraphEdgeBuildInputs, GraphFactDiagnostics, SourceStore};
use crate::codebase::ts_resolver::{
    config_inputs, resolve_package_dir_extends, TsConfigDiagnosticKind,
};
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
                let target = resolved.or_else(|| workspace_base(workspace, &raw, sources));
                match target {
                    Some(base)
                        if project_file(&base) && inputs.graph_files.contains_visible(&base) =>
                    {
                        targets.push(base);
                    }
                    Some(base) if base.is_file() => {}
                    _ => gaps.push((
                        TsConfigDiagnosticKind::InvalidExtends,
                        format!("{} cannot resolve extends '{raw}'", path.display()),
                    )),
                }
            }
            (targets, gaps)
        },
        |_| true,
        |path, gaps| {
            let kind = gaps[0].0;
            let detail = gaps
                .into_iter()
                .map(|(_, detail)| detail)
                .collect::<Vec<_>>()
                .join("; ");
            diagnostics
                .config_input_gaps
                .entry(path)
                .or_insert((kind, detail));
        },
    );
}

fn workspace_base(
    workspace: &IndexedWorkspaceMap,
    raw: &str,
    sources: &SourceStore,
) -> Option<PathBuf> {
    let (name, subpath) = package_name_and_subpath(raw)?;
    let package = workspace.package_by_name(&name)?;
    resolve_package_dir_extends(&package.dir, subpath.as_deref(), Some(sources))
}
