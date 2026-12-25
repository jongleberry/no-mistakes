use super::super::BaseDir;
use super::oxlint;
use super::types::is_optional_glob;
use super::types::{Extracted, PathMatch};
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use serde_yaml::Value;

pub fn matches_preset(preset: &str, filename: &str, rel: &str) -> bool {
    match preset {
        "oxlintrc" => filename == ".oxlintrc.json" || filename == ".oxlintrc.jsonc",
        "knip" => filename == "knip.json" || filename == "knip.jsonc",
        "dependabot" => rel == ".github/dependabot.yml" || rel == ".github/dependabot.yaml",
        "sgconfig" => filename == "sgconfig.yml" || filename == "sgconfig.yaml",
        "syncpack" => filename == ".syncpackrc.json",
        "coverage-rules" => filename == ".coverage-rules.yml" || filename == ".coverage-rules.yaml",
        "pnpm-workspace-filters" => {
            (rel.starts_with(".github/workflows/")
                && (rel.ends_with(".yml") || rel.ends_with(".yaml")))
                || (rel.starts_with(".github/actions/") && rel.ends_with("/action.yml"))
                || (rel.starts_with(".github/actions/") && rel.ends_with("/action.yaml"))
        }
        "no-mistakes" => is_no_mistakes_config_path(rel),
        _ => false,
    }
}

fn is_no_mistakes_config_path(rel: &str) -> bool {
    let supported_extension = [".yaml", ".yml", ".json", ".jsonc"]
        .iter()
        .any(|extension| rel.ends_with(extension));
    (rel.strip_prefix(".no-mistakes/")
        .is_some_and(|fragment| fragment.split('/').count() >= 2)
        || rel == ".no-mistakes.yml"
        || rel == ".no-mistakes.yaml"
        || rel == ".no-mistakes.json"
        || rel == ".no-mistakes.jsonc")
        && supported_extension
}

pub fn is_supported_preset(preset: &str) -> bool {
    matches!(
        preset,
        "oxlintrc"
            | "knip"
            | "dependabot"
            | "sgconfig"
            | "syncpack"
            | "coverage-rules"
            | "pnpm-workspace-filters"
            | "no-mistakes"
    )
}

pub fn extract(preset: &str, value: &Value) -> Vec<Extracted> {
    match preset {
        "oxlintrc" => oxlint::extract(value),
        "knip" => knip(value),
        "dependabot" => dependabot(value),
        "sgconfig" => strings_at(value, "ruleDirs", false, BaseDir::ConfigFile),
        "syncpack" => strings_at(value, "source", true, BaseDir::Root),
        "coverage-rules" => coverage_rules(value),
        _ => Vec::new(),
    }
}

fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(value) => vec![value.clone()],
        Value::Sequence(values) => values
            .iter()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn strings_at(value: &Value, key: &str, allow_globs: bool, base_dir: BaseDir) -> Vec<Extracted> {
    strings(value.get(key).unwrap_or(&Value::Null))
        .into_iter()
        .enumerate()
        .map(|(index, path)| Extracted {
            at: ConfigPath::default().key(key).index(index),
            label: None,
            value: path,
            matching: PathMatch::from(allow_globs),
            base_dir,
        })
        .collect()
}

fn dependabot(value: &Value) -> Vec<Extracted> {
    let Some(updates) = value.get("updates").and_then(Value::as_sequence) else {
        return Vec::new();
    };
    updates
        .iter()
        .enumerate()
        .filter_map(|(index, update)| {
            let directory = update.get("directory")?.as_str()?;
            Some(Extracted {
                at: ConfigPath::default()
                    .key("updates")
                    .index(index)
                    .key("directory"),
                label: None,
                value: normalize_root_directory(directory),
                matching: PathMatch::Path,
                base_dir: BaseDir::Root,
            })
        })
        .collect()
}

fn normalize_root_directory(directory: &str) -> String {
    let trimmed = directory.trim_start_matches('/');
    if trimmed.is_empty() {
        ".".to_string()
    } else {
        trimmed.to_string()
    }
}

fn coverage_rules(value: &Value) -> Vec<Extracted> {
    let Some(rules) = value.get("rules").and_then(Value::as_sequence) else {
        return Vec::new();
    };
    rules
        .iter()
        .enumerate()
        .filter_map(|(index, rule)| {
            let paths = rule.get("paths")?.as_str()?;
            if is_optional_glob(paths) {
                return None;
            }
            Some(Extracted {
                at: ConfigPath::default().key("rules").index(index).key("paths"),
                label: None,
                value: paths.to_string(),
                matching: PathMatch::PathOrGlob,
                base_dir: BaseDir::Root,
            })
        })
        .collect()
}

fn knip(value: &Value) -> Vec<Extracted> {
    let Some(workspaces) = value.get("workspaces").and_then(Value::as_mapping) else {
        return Vec::new();
    };
    let mut extracted = Vec::new();
    for (workspace, config) in workspaces {
        let Some(workspace) = workspace.as_str() else {
            continue;
        };
        knip_workspace(&mut extracted, workspace, config);
    }
    extracted
}

fn knip_workspace(extracted: &mut Vec<Extracted>, workspace: &str, config: &Value) {
    let prefix = if workspace == "." {
        String::new()
    } else {
        format!("{workspace}/")
    };
    for key in ["entry", "project"] {
        for (index, path) in strings(config.get(key).unwrap_or(&Value::Null))
            .into_iter()
            .enumerate()
        {
            if is_optional_glob(&path) {
                continue;
            }
            let path = path.strip_suffix('!').unwrap_or(&path);
            extracted.push(Extracted {
                at: ConfigPath::default()
                    .key("workspaces")
                    .key(workspace)
                    .key(key)
                    .index(index),
                label: None,
                value: format!("{prefix}{path}"),
                matching: PathMatch::PathOrGlob,
                base_dir: BaseDir::Root,
            });
        }
    }
}
