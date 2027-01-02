use super::model::{AngularProject, AngularTarget, BuilderKind, TargetKind};
use crate::codebase::ts_resolver::normalize_path;
use serde_json::Value;
use std::path::Path;

pub(crate) fn parse_jsonc(source: &str) -> Result<Value, String> {
    jsonc_parser::parse_to_serde_value::<Option<Value>>(
        source,
        &crate::config::jsonc_parse_options(),
    )
    .map_err(|err| err.to_string())?
    .ok_or_else(|| "empty document".to_string())
}

pub(crate) fn mentions_angular_executor(source: &str) -> bool {
    source.contains("@angular/build:")
        || source.contains("@angular-devkit/build-angular:")
        || source.contains("@nx/angular:")
        || source.contains("@nrwl/angular:")
}

const PLAIN: BuilderKind = BuilderKind {
    server_option: false,
    server_main: false,
};

pub(crate) fn target_kind(target: &Value) -> Option<TargetKind> {
    let builder = target
        .get("builder")
        .or_else(|| target.get("executor"))
        .and_then(Value::as_str)?;
    if builder == "@angular/build:unit-test" {
        return Some(TargetKind::UnitTest);
    }
    if let Some(suffix) = builder
        .strip_prefix("@angular/build:")
        .or_else(|| builder.strip_prefix("@angular-devkit/build-angular:"))
    {
        return Some(TargetKind::Build(match suffix {
            "application" => BuilderKind {
                server_option: true,
                ..PLAIN
            },
            "server" => BuilderKind {
                server_main: true,
                ..PLAIN
            },
            _ => PLAIN,
        }));
    }
    let suffix = builder
        .strip_prefix("@nx/angular:")
        .or_else(|| builder.strip_prefix("@nrwl/angular:"))?;
    match suffix {
        "application" => Some(TargetKind::Build(BuilderKind {
            server_option: true,
            ..PLAIN
        })),
        "browser-esbuild" | "webpack-browser" => Some(TargetKind::Build(PLAIN)),
        "webpack-server" => Some(TargetKind::Build(BuilderKind {
            server_main: true,
            ..PLAIN
        })),
        _ => None,
    }
}

/// Keep each target's `options` and configurations apart, in manifest order.
pub(crate) fn project_from_value(
    name: &str,
    value: &Value,
    base_dir: &Path,
    root: &Path,
) -> AngularProject {
    let mut targets = Vec::new();
    for key in ["architect", "targets"] {
        let Some(declared) = value.get(key).and_then(Value::as_object) else {
            continue;
        };
        for (target_name, target) in declared {
            let Some(kind) = target_kind(target) else {
                continue;
            };
            targets.push(AngularTarget {
                name: target_name.clone(),
                kind,
                options: target.get("options").cloned(),
                configurations: target
                    .get("configurations")
                    .and_then(Value::as_object)
                    .map(|all| all.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default(),
                default_configuration: target
                    .get("defaultConfiguration")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            });
        }
    }
    let base_dir = normalize_path(base_dir);
    AngularProject {
        name: name.to_string(),
        root: normalize_path(&base_dir.join(root)),
        base_dir,
        targets,
    }
}
