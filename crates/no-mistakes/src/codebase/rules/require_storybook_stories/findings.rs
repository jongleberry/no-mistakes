use super::types::{GlobMatcher, Options};
use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::{normalize_path, ImportResolution};
use crate::codebase::ts_source::relative_slash_path;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn namespace_import_findings(
    root: &Path,
    project_root: &Path,
    shared: &CheckFactMap,
    story_files: &BTreeSet<PathBuf>,
    resolver: &dyn ImportResolution,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for file in story_files {
        let Some(facts) = shared
            .ts
            .get(file)
            .filter(|facts| facts.parse_error.is_none())
            .and_then(|facts| facts.storybook.as_ref())
        else {
            continue;
        };
        for import in &facts.used_runtime_imports {
            if !import.namespace {
                continue;
            }
            let Some(target_path) = resolver
                .resolve(&import.source, file)
                .map(|p| normalize_path(&p))
            else {
                continue;
            };
            if !target_path.starts_with(project_root) {
                continue;
            }
            findings.push(RuleFinding { causes: Vec::new(),
                rule: RULE_ID.to_string(),
                file: relative_slash_path(root, file),
                line: import.line as usize,
                message: format!(
                    "Storybook namespace import `{}` is ambiguous for component coverage; import covered components by name or default export.",
                    import.local
                ),
                import: Some(import.source.clone()),
                target: None, uncovered_lines: Vec::new()
            });
        }
    }
    findings
}

pub(super) fn stale_or_blank_allow_findings(
    root: &Path,
    project_root: &Path,
    opts: &Options,
    component_keys: &HashSet<String>,
    _allow_files: &GlobMatcher,
    shared: &CheckFactMap,
    audit: Option<(
        &super::super::allow_audit::CheckedScope,
        &super::source_failures::SourceFailures<'_>,
        &super::source_failures::SourceFailures<'_>,
    )>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (key, reason) in &opts.allow_components {
        let file = key.split_once('#').map_or(key.as_str(), |(file, _)| file);
        let eligible = audit.is_none_or(|(scope, selected, catalog)| {
            let resolved = crate::config::resolve(project_root, Path::new(file));
            scope.exact(&relative_slash_path(root, &resolved))
                && !selected.failed_file(&resolved)
                && !catalog.failed()
        });
        if reason.trim().is_empty() || (eligible && !component_keys.contains(key)) {
            findings.push(component_allow_finding(root, project_root, key, reason));
        }
    }
    for (pattern, reason) in &opts.allow_files {
        if reason.trim().is_empty() {
            findings.push(file_allow_finding(pattern, "must include a reason"));
            continue;
        }
        let matcher = GlobMatcher::new(std::iter::once(pattern))
            .expect("allow_files patterns are validated before stale allow checks");
        let found = shared.files().iter().any(|path| {
            path.starts_with(project_root)
                && matcher.is_match(&relative_slash_path(project_root, path))
        });
        if !found
            && audit.is_none_or(|(scope, _, catalog)| {
                !catalog.failed()
                    && scope.glob(&relative_slash_path(
                        root,
                        &crate::config::resolve(project_root, Path::new(pattern)),
                    ))
            })
        {
            findings.push(file_allow_finding(
                pattern,
                "does not match any project file",
            ));
        }
    }
    findings
}

fn component_allow_finding(
    root: &Path,
    project_root: &Path,
    key: &str,
    reason: &str,
) -> RuleFinding {
    let file = key.split_once('#').map(|(file, _)| file).unwrap_or(key);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &crate::config::resolve(project_root, Path::new(file))),
        line: 1,
        message: if reason.trim().is_empty() {
            format!("Storybook component opt-out `{key}` must include a reason.")
        } else {
            format!("Storybook component opt-out `{key}` does not match a selected component.")
        },
        import: None,
        target: Some(key.to_string()),
    }
}

fn file_allow_finding(pattern: &str, reason: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: pattern.to_string(),
        line: 1,
        message: format!("Storybook file opt-out `{pattern}` {reason}."),
        import: None,
        target: None,
    }
}

pub(super) fn allow_scope(
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
    components: &[super::types::Component],
) -> super::super::allow_audit::CheckedScope {
    let files = components
        .iter()
        .map(|component| component.file.clone())
        .collect::<Vec<_>>();
    super::super::allow_audit::CheckedScope::new(root, Some(sources), &files)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
