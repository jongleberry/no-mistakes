use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
pub mod patterns;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use patterns::path_under_package_roots;
use std::{collections::HashSet, path::Path};

pub const RULE_ID: &str = "package-json-workspace-coverage";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub package_roots: Vec<String>,
    pub allowlist: Vec<String>,
    pub require_named_package: bool,
}

pub struct CoverageSets<'a> {
    pub allowlist: &'a HashSet<String>,
    pub workspace_dirs: &'a HashSet<String>,
    pub covered_workspace_dirs: &'a HashSet<String>,
}

pub fn package_findings(
    root: &Path,
    opts: &Options,
    path: &Path,
    manifest: impl Fn() -> Option<std::sync::Arc<serde_json::Value>>,
    unparsed: Option<(usize, String)>,
    sets: &CoverageSets<'_>,
) -> Vec<RuleFinding> {
    if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
        return Vec::new();
    }
    let rel = relative_slash_path(root, path);
    if sets.allowlist.contains(rel.as_str()) {
        return Vec::new();
    }
    let dir = path
        .parent()
        .expect("discovered package.json paths have a parent directory");
    let dir_rel = relative_slash_path(root, dir);
    if dir_rel.is_empty() || !path_under_package_roots(&dir_rel, &opts.package_roots) {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let mut is_unparsed = false;
    if let Some((line, error)) = unparsed {
        if opts.require_named_package {
            // The manifest cannot be parsed, so only its `name` field is
            // unchecked; workspace coverage is still judged from the path.
            is_unparsed = true;
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line,
                message: format!(
                    "{rel}: cannot be parsed as JSON, so its `name` field is not checked: {error}. Fix the file (JSON allows no comments), or leave out a template with the rule entry's `exclude`"
                ),
                import: None,
                target: Some("unanalyzable".to_string()),
            });
        }
    } else if manifest().is_none() && opts.require_named_package {
        return Vec::new();
    }
    let unnamed = !is_unparsed
        && opts.require_named_package
        && package_name(manifest().as_deref())
            .filter(|name| !name.is_empty())
            .is_none();
    if unnamed {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.clone(),
            line: 1,
            message: format!("{rel}: package.json must declare a name"),
            import: None,
            target: Some(dir_rel.clone()),
        });
    }
    let canonical = sets.workspace_dirs.contains(&dir_rel);
    let loosely_covered = sets.covered_workspace_dirs.contains(&dir_rel);
    if canonical || (loosely_covered && (is_unparsed || unnamed || !opts.require_named_package)) {
        return findings;
    }
    findings.push(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.clone(),
        line: 1,
        message: format!("{rel}: package directory is not covered by the workspace config"),
        import: None,
        target: Some(dir_rel),
    });
    findings
}

fn package_name(json: Option<&serde_json::Value>) -> Option<String> {
    json?.get("name")?.as_str().map(str::to_string)
}

#[cfg(test)]
mod tests;
