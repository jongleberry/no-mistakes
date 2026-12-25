pub const RULE_ID: &str = "pnpm-overrides-ban";

const FIX: &str = "Fix dependency metadata upstream or upgrade the parent dependency instead.";

pub(crate) mod keys;
use keys::{json_key_line, json_nested_key_line, yaml_has_key, yaml_top_level_key_line};
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::path::Path;

pub fn workspace(
    root: &Path,
    path: &Path,
    source: &str,
    value: &serde_yaml::Value,
) -> Option<RuleFinding> {
    yaml_has_key(value, "overrides").then(|| workspace_finding(root, path, source))
}

pub fn workspace_finding(root: &Path, path: &Path, source: &str) -> RuleFinding {
    finding(
        root,
        path,
        yaml_top_level_key_line(source, "overrides"),
        format!("top-level \"overrides\" is banned. {FIX}"),
    )
}

pub fn package(
    root: &Path,
    path: &Path,
    source: &str,
    json: &serde_json::Value,
) -> Vec<RuleFinding> {
    let Some(object) = json.as_object() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    if object.contains_key("overrides") {
        findings.push(finding(
            root,
            path,
            json_key_line(source, "overrides"),
            format!("top-level \"overrides\" is banned. {FIX}"),
        ));
    }
    // pnpm 10 applies Yarn's `resolutions` field as overrides, from the root
    // manifest of a workspace only.
    if object.contains_key("resolutions") && is_workspace_root(root, path) {
        findings.push(finding(
            root,
            path,
            json_key_line(source, "resolutions"),
            format!("\"resolutions\" in a root package.json is banned. {FIX}"),
        ));
    }
    if object
        .get("pnpm")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|pnpm| pnpm.contains_key("overrides"))
    {
        findings.push(finding(
            root,
            path,
            json_nested_key_line(source, "pnpm", "overrides"),
            format!("\"pnpm.overrides\" is banned. {FIX}"),
        ));
    }
    findings
}

/// The manifest at the analysis root, or one beside a `pnpm-workspace.yaml`.
fn is_workspace_root(root: &Path, manifest: &Path) -> bool {
    relative_slash_path(root, manifest) == "package.json"
        || manifest.with_file_name("pnpm-workspace.yaml").is_file()
}

pub fn finding(root: &Path, path: &Path, line: usize, message: impl Into<String>) -> RuleFinding {
    let file = relative_slash_path(root, path);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.clone(),
        line,
        message: format!("{file}: {}", message.into()),
        import: None,
        target: None,
    }
}

#[cfg(test)]
mod keys_tests;
