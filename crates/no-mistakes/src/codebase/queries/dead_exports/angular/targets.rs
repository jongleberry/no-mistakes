use super::super::super::shared::Target;
use super::AngularManifest;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy)]
pub(super) struct BuilderKind {
    pub(super) server_option: bool,
    pub(super) server_main: bool,
}

pub(super) fn mentions_angular_executor(source: &str) -> bool {
    source.contains("@angular/build:")
        || source.contains("@angular-devkit/build-angular:")
        || source.contains("@nx/angular:")
        || source.contains("@nrwl/angular:")
}

pub(super) fn inspect_project_targets(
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
            let Some(kind) = builder_kind(target_val) else {
                continue;
            };
            if let Some(options) = target_val.get("options") {
                inspect_options(target, base_dir, options, kind, visible, out);
            }
            if let Some(configs) = target_val.get("configurations").and_then(Value::as_object) {
                for cfg in configs.values() {
                    inspect_options(target, base_dir, cfg, kind, visible, out);
                }
            }
        }
    }
}

fn builder_kind(target_val: &Value) -> Option<BuilderKind> {
    let builder = target_val
        .get("builder")
        .or_else(|| target_val.get("executor"))
        .and_then(Value::as_str)?;
    if let Some(suffix) = builder
        .strip_prefix("@angular/build:")
        .or_else(|| builder.strip_prefix("@angular-devkit/build-angular:"))
    {
        return Some(match suffix {
            "application" => BuilderKind {
                server_option: true,
                server_main: false,
            },
            "server" => BuilderKind {
                server_option: false,
                server_main: true,
            },
            _ => BuilderKind {
                server_option: false,
                server_main: false,
            },
        });
    }
    let suffix = builder
        .strip_prefix("@nx/angular:")
        .or_else(|| builder.strip_prefix("@nrwl/angular:"))?;
    match suffix {
        "application" => Some(BuilderKind {
            server_option: true,
            server_main: false,
        }),
        "browser-esbuild" | "webpack-browser" => Some(BuilderKind {
            server_option: false,
            server_main: false,
        }),
        "webpack-server" => Some(BuilderKind {
            server_option: false,
            server_main: true,
        }),
        _ => None,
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
