//! Non-failing `check` warnings for rule entries that select nothing.
use super::integration_test_no_mocks;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::{supported_test_targets, RuleDef};
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub fn target_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    visible: &[PathBuf],
    sources: &SourceStore,
) -> Vec<String> {
    let mut warnings = Vec::new();
    for (index, rule) in config.rules.iter().enumerate() {
        if !rule.enabled {
            continue;
        }
        let entry = ConfigPath::default().key("rules").index(index);
        let mut warn = |path: ConfigPath, detail: String| {
            let place = location(root, config, sources, path, &entry);
            warnings.push(format!("{place}: rules[{index}] ({}) {detail}", rule.rule));
        };
        if !config.rule_has_effective_target(rule) {
            warn(entry.clone(), missing_target(rule));
        } else if rule.rule == integration_test_no_mocks::RULE_ID {
            for (runner, position, name) in
                integration_test_no_mocks::unknown_projects(root, config, rule, visible)
            {
                let path = entry.clone().key("tests").key(runner).index(position);
                warn(
                    path,
                    format!(
                        "names the {runner} project `{name}`, which is not in `tests.{runner}.projects` or in a {runner} config that could be read, so it selects no files; fix the name or declare the project"
                    ),
                );
            }
        }
    }
    warnings
}

fn missing_target(rule: &RuleDef) -> String {
    let supported = supported_test_targets(&rule.rule);
    let unused: Vec<_> = [
        ("tests.vitest", &rule.tests.vitest),
        ("tests.playwright", &rule.tests.playwright),
        ("tests.dotnet", &rule.tests.dotnet),
        ("tests.swift", &rule.tests.swift),
    ]
    .into_iter()
    .filter(|(_, names)| !names.is_empty())
    .map(|(selector, _)| format!("`{selector}`"))
    .collect();
    let mut detail = "has no target, so it never runs".to_string();
    if !unused.is_empty() {
        detail.push_str(&format!(
            "; this rule cannot be targeted with {}",
            unused.join(" or ")
        ));
    } else if !rule.include.is_empty() {
        detail.push_str("; `include` only narrows a target");
    }
    detail.push_str("; add `scope: repository` or `projects`");
    for selector in supported {
        detail.push_str(&format!(" or `{selector}`"));
    }
    detail
}

fn location(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    mut path: ConfigPath,
    entry: &ConfigPath,
) -> String {
    loop {
        let (file, local) = match config.config_provenance.origin(&path) {
            Some((file, local)) => (Some(file), local),
            None => (config.loaded_config_path.0.as_deref(), path.clone()),
        };
        let Some(file) = file else {
            return ".no-mistakes.yml:1".to_string();
        };
        let line = sources
            .config_locations(file)
            .and_then(|locations| locations.line(&local));
        if line.is_some() || path == *entry {
            let line = line.unwrap_or(1);
            return format!("{}:{line}", relative_slash_path(root, file));
        }
        path.pop();
    }
}
