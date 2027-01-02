use super::super::GraphEdgeBuildInputs;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) fn include_paths(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
    owner: &Path,
) -> Vec<PathBuf> {
    for dir in owner
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(inputs.root))
    {
        for name in ["project.json", "angular.json"] {
            let path = dir.join(name);
            if !super::candidate(inputs.graph_files, &path) {
                continue;
            }
            let Ok(config) = sources.task_config(&path, name) else {
                continue;
            };
            if name == "project.json" {
                if let Some(paths) = paths(&config, inputs.root) {
                    return paths;
                }
            } else if let Some(projects) = config.get("projects").and_then(Value::as_object) {
                let project = projects
                    .values()
                    .filter_map(|project| {
                        let root = normalize_path(&dir.join(project.get("root")?.as_str()?));
                        owner
                            .starts_with(&root)
                            .then_some((root.components().count(), project))
                    })
                    .max_by_key(|(depth, _)| *depth);
                if let Some((_, project)) = project {
                    return paths(project, dir).unwrap_or_default();
                }
            }
        }
    }
    Vec::new()
}

fn paths(project: &Value, base: &Path) -> Option<Vec<PathBuf>> {
    let targets = project
        .get("architect")
        .or_else(|| project.get("targets"))?;
    let paths = targets
        .pointer("/build/options/stylePreprocessorOptions/includePaths")?
        .as_array()?;
    Some(
        paths
            .iter()
            .filter_map(Value::as_str)
            .map(|path| normalize_path(&base.join(path)))
            .collect(),
    )
}
