mod projects;

use anyhow::Result;
use no_mistakes_rule_kernel::finding::{sort_by_file_and_message, RuleFinding};
use no_mistakes_rule_kernel::paths::relative_slash_path;
pub use projects::VitestProject;
use projects::{build_project_globs, matching_projects, may_be_owned};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "vitest-project-mapping";

const DEFAULT_TEST_EXTENSIONS: &[&str] = &[
    ".test.mts",
    ".test.mtsx",
    ".test.cts",
    ".test.ctsx",
    ".test.ts",
    ".test.tsx",
    ".test.mjs",
    ".test.mjsx",
    ".test.cjs",
    ".test.cjsx",
    ".test.js",
    ".test.jsx",
    ".spec.mts",
    ".spec.mtsx",
    ".spec.cts",
    ".spec.ctsx",
    ".spec.ts",
    ".spec.tsx",
    ".spec.mjs",
    ".spec.mjsx",
    ".spec.cjs",
    ".spec.cjsx",
    ".spec.js",
    ".spec.jsx",
];
const DEFAULT_TEST_DIR_EXTENSIONS: &[&str] = &[
    ".mts", ".mtsx", ".cts", ".ctsx", ".ts", ".tsx", ".mjs", ".mjsx", ".cjs", ".cjsx", ".js",
    ".jsx",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub scopes: Vec<String>,
    pub test_extensions: Vec<String>,
    pub explicit_projects_only: bool,
}

/// Keep import analysis within the rule's test-name policy.
pub fn test_candidate(opts: &Options) -> impl Fn(&str) -> bool + '_ {
    let extensions = test_extensions(opts);
    move |rel| is_test_file(rel, &extensions, opts.test_extensions.is_empty())
}

pub fn scan_projects(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    target_roots: &[PathBuf],
    projects: &[VitestProject],
) -> Result<Vec<RuleFinding>> {
    if files.is_empty() || projects.is_empty() {
        return Ok(Vec::new());
    }

    let project_globs = build_project_globs(projects)?;
    let test_extensions = test_extensions(opts);

    let mut findings = Vec::new();
    for path in files {
        let rel = relative_slash_path(root, path);
        let match_rels = relative_paths_for_matching(root, path, target_roots);
        if !is_test_file(&rel, &test_extensions, opts.test_extensions.is_empty())
            || !match_rels.iter().any(|rel| in_scope(rel, &opts.scopes))
        {
            continue;
        }
        let candidates = matching_projects(&rel, &project_globs);
        let possible = !candidates.is_empty() || may_be_owned(&rel, &project_globs);
        let owners = candidates.into_iter().filter(|(_, proven)| *proven);
        let matches = owners.map(|(name, _)| name).collect::<Vec<_>>();
        match matches.as_slice() {
            [_one] => {}
            // An unread config can own it, and the rule reports that config.
            [] if possible => {}
            // Without a project to ask, a file under `__tests__/` can also be a helper.
            [] if !has_test_name(&rel, &test_extensions) => {}
            [] => findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: 1,
                message: format!("{rel}: Vitest test file does not map to any Vitest project"),
                import: None,
                target: None,
            }),
            many => findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: 1,
                message: format!(
                    "{rel}: Vitest test file maps to multiple Vitest projects: {}",
                    many.join(", ")
                ),
                import: None,
                target: Some(many.join(",")),
            }),
        }
    }
    sort_by_file_and_message(&mut findings);
    Ok(findings)
}

fn test_extensions(opts: &Options) -> Vec<&str> {
    if opts.test_extensions.is_empty() {
        DEFAULT_TEST_EXTENSIONS.to_vec()
    } else {
        opts.test_extensions.iter().map(String::as_str).collect()
    }
}

fn has_test_name(rel: &str, test_extensions: &[&str]) -> bool {
    test_extensions
        .iter()
        .any(|extension| rel.ends_with(extension))
}

fn is_test_file(rel: &str, test_extensions: &[&str], default_extensions: bool) -> bool {
    has_test_name(rel, test_extensions)
        || (default_extensions
            && (rel.starts_with("__tests__/") || rel.contains("/__tests__/"))
            && DEFAULT_TEST_DIR_EXTENSIONS
                .iter()
                .any(|extension| rel.ends_with(extension)))
}

fn in_scope(rel: &str, scopes: &[String]) -> bool {
    scopes.is_empty() || scopes.iter().any(|scope| rel_in_scope(rel, scope))
}

fn rel_in_scope(rel: &str, scope: &str) -> bool {
    let scope = normalize_scope(scope);
    scope.is_empty() || rel == scope || rel.starts_with(&format!("{scope}/"))
}

pub(super) fn normalize_scope(scope: &str) -> String {
    let mut parts = Vec::new();
    for part in scope.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

fn relative_paths_for_matching(root: &Path, file: &Path, target_roots: &[PathBuf]) -> Vec<String> {
    let mut paths = target_roots
        .iter()
        .filter(|target_root| file.starts_with(target_root))
        .map(|target_root| relative_slash_path(target_root, file))
        .collect::<Vec<_>>();
    let repo_rel = relative_slash_path(root, file);
    if !paths.contains(&repo_rel) {
        paths.push(repo_rel);
    }
    paths
}

#[cfg(test)]
mod tests;
