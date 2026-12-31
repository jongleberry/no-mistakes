use super::super::super::diagnostics::Reason;
use super::super::super::shared::Target;
use super::AngularManifest;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use serde_json::Value;
use std::path::Path;

/// Reads Angular CLI (`angular.json`) and Nx (`project.json`) build manifests
/// via the request `SourceStore` so `dead-exports` recognizes `fileReplacements`
/// targets and SSR `server` entrypoints.
pub(super) fn inspect(target: &Target) -> AngularManifest {
    let mut out = AngularManifest {
        server_entry: false,
        replaced_files: Vec::new(),
        malformed_manifests: Vec::new(),
    };
    let visible = target.visible_files();
    for manifest in visible {
        match manifest.file_name().and_then(|n| n.to_str()) {
            Some("angular.json") => inspect_angular_json(target, manifest, visible, &mut out),
            Some("project.json") => inspect_nx_project_json(target, manifest, visible, &mut out),
            _ => {}
        }
    }
    out.replaced_files.sort();
    out.replaced_files.dedup();
    out.malformed_manifests.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn read_json(
    target: &Target,
    manifest: &Path,
    out: &mut AngularManifest,
    only_if_angular: bool,
) -> Option<Value> {
    let source = match target.sources.read_source_path(manifest) {
        Ok(source) => source,
        Err(err) => {
            if !only_if_angular {
                out.malformed_manifests.push((
                    manifest.to_path_buf(),
                    Reason::OperationalError,
                    err.to_string(),
                ));
            }
            return None;
        }
    };
    if only_if_angular
        && !source.contains("@angular/build:")
        && !source.contains("@angular-devkit/build-angular:")
    {
        return None;
    }
    match serde_json::from_str(&source) {
        Ok(value) => Some(value),
        Err(err) => {
            out.malformed_manifests.push((
                manifest.to_path_buf(),
                Reason::ParseError,
                format!("invalid Angular manifest JSON: {err}"),
            ));
            None
        }
    }
}

fn inspect_angular_json(
    target: &Target,
    manifest: &Path,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let Some(value) = read_json(target, manifest, out, false) else {
        return;
    };
    if let (Some(base_dir), Some(projects)) = (
        manifest.parent(),
        value.get("projects").and_then(Value::as_object),
    ) {
        for project in projects.values() {
            inspect_project_targets(target, base_dir, project, visible, out);
        }
    }
}

fn inspect_nx_project_json(
    target: &Target,
    manifest: &Path,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let Some(value) = read_json(target, manifest, out, true) else {
        return;
    };
    let base_dir = nx_workspace_root(&target.root, manifest, visible);
    inspect_project_targets(target, base_dir, &value, visible, out);
}

fn nx_workspace_root<'a>(repo_root: &'a Path, manifest: &'a Path, visible: &PathSet) -> &'a Path {
    manifest
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(repo_root))
        .find(|p| visible.contains(&p.join("nx.json")) || visible.contains(&p.join("angular.json")))
        .unwrap_or(repo_root)
}

fn inspect_project_targets(
    target: &Target,
    base_dir: &Path,
    project: &Value,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    for key in ["architect", "targets"] {
        let Some(targets) = project.get(key).and_then(Value::as_object) else {
            continue;
        };
        for target_val in targets.values() {
            let Some(builder) = angular_builder(target_val) else {
                continue;
            };
            let is_server = builder.ends_with(":server");
            if let Some(options) = target_val.get("options") {
                inspect_options(target, base_dir, options, is_server, visible, out);
            }
            if let Some(configs) = target_val.get("configurations").and_then(Value::as_object) {
                for cfg in configs.values() {
                    inspect_options(target, base_dir, cfg, is_server, visible, out);
                }
            }
        }
    }
}

fn angular_builder(target_val: &Value) -> Option<&str> {
    let builder = target_val
        .get("builder")
        .or_else(|| target_val.get("executor"))
        .and_then(Value::as_str)?;
    (builder.starts_with("@angular/build:")
        || builder.starts_with("@angular-devkit/build-angular:"))
    .then_some(builder)
}

fn inspect_options(
    target: &Target,
    base_dir: &Path,
    options: &Value,
    is_server: bool,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let matches = |key: &str| {
        options
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|raw| normalize_path(&base_dir.join(raw)) == target.abs_file)
    };
    if matches("server") || (is_server && matches("main")) {
        out.server_entry = true;
    }
    let Some(replacements) = options.get("fileReplacements").and_then(Value::as_array) else {
        return;
    };
    for entry in replacements {
        let (Some(replace), Some(with)) = (
            entry.get("replace").and_then(Value::as_str),
            entry.get("with").and_then(Value::as_str),
        ) else {
            continue;
        };
        let replace_path = normalize_path(&base_dir.join(replace));
        if normalize_path(&base_dir.join(with)) == target.abs_file
            && replace_path != target.abs_file
            && visible.contains(&replace_path)
        {
            out.replaced_files.push(replace_path);
        }
    }
}
