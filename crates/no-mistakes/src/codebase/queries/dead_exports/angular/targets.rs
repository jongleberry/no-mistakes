use super::super::super::shared::Target;
use super::AngularManifest;
use crate::codebase::angular_workspace::{AngularProject, BuilderKind, TargetKind};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use serde_json::Value;
use std::path::Path;

pub(super) fn inspect_project(
    target: &Target,
    project: &AngularProject,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    for declared in &project.targets {
        let TargetKind::Build(kind) = declared.kind else {
            continue;
        };
        let layers = declared
            .options
            .iter()
            .chain(declared.configurations.iter().map(|(_, value)| value));
        for options in layers {
            inspect_options(target, &project.base_dir, options, kind, visible, out);
        }
    }
}

fn inspect_options(
    target: &Target,
    base_dir: &Path,
    options: &Value,
    kind: BuilderKind,
    visible: &PathSet,
    out: &mut AngularManifest,
) {
    let matches_path = |raw: &str| normalize_path(&base_dir.join(raw)) == target.abs_file;
    if kind.server_option {
        if options
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(matches_path)
        {
            out.server_entry = true;
        }
        if options
            .get("ssr")
            .and_then(|v| v.get("entry"))
            .and_then(Value::as_str)
            .is_some_and(matches_path)
        {
            out.ssr_entry = true;
        }
    }
    if kind.server_main
        && options
            .get("main")
            .and_then(Value::as_str)
            .is_some_and(matches_path)
    {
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
        if matches_path(with) && replace_path != target.abs_file && visible.contains(&replace_path)
        {
            out.replaced_files.push(replace_path);
        }
    }
}
