use super::types::{GlobMatcher, Options};
use super::RULE_ID;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, ImportResolution};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::config_entries::{ConfigEntries, Entry};
use no_mistakes_rule_kernel::finding::RuleFinding;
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
    (config, in_scope): (&ConfigEntries, &dyn Fn(&str) -> bool),
    shared: &CheckFactMap,
    audit: Option<(
        &no_mistakes_core::codebase::rules::allow_audit::CheckedScope,
        &super::source_failures::SourceFailures<'_>,
        &super::source_failures::SourceFailures<'_>,
    )>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (key, reason) in &opts.allow_components {
        let file = key.split_once('#').map_or(key.as_str(), |(file, _)| file);
        let resolved = no_mistakes_core::config::resolve(project_root, Path::new(file));
        let relative = relative_slash_path(root, &resolved);
        let eligible = audit.is_none_or(|(scope, selected, catalog)| {
            scope.exact(&relative) && !selected.failed_file(&resolved) && !catalog.failed()
        });
        // Beside a file directive, the opt-out is what keeps the component quiet. Calling both
        // redundant would lead the reader to remove both.
        let eligible = eligible && !super::selection::file_disabled(shared, &resolved);
        if in_scope(&relative)
            && (reason.trim().is_empty() || (eligible && !component_keys.contains(key)))
        {
            findings.push(component_allow_finding(config, key, reason));
        }
    }
    for (pattern, reason) in opts
        .allow_files
        .iter()
        .filter(|(pattern, _)| in_scope(pattern))
    {
        if reason.trim().is_empty() {
            findings.push(file_allow_finding(config, pattern, "must include a reason"));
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
                        &no_mistakes_core::config::resolve(project_root, Path::new(pattern)),
                    ))
            })
        {
            findings.push(file_allow_finding(
                config,
                pattern,
                "does not match any project file; remove the entry",
            ));
        }
    }
    findings
}

fn component_allow_finding(config: &ConfigEntries, key: &str, reason: &str) -> RuleFinding {
    let problem = if reason.trim().is_empty() {
        "must include a reason"
    } else {
        "does not match a selected component; remove the entry"
    };
    config.finding(
        RULE_ID,
        ("allowComponents", Entry::Key(key)),
        format!("Storybook component opt-out `{key}` {problem}."),
        key.to_string(),
    )
}

fn file_allow_finding(config: &ConfigEntries, pattern: &str, reason: &str) -> RuleFinding {
    RuleFinding {
        target: None,
        ..config.finding(
            RULE_ID,
            ("allowFiles", Entry::Key(pattern)),
            format!("Storybook file opt-out `{pattern}` {reason}."),
            String::new(),
        )
    }
}

pub(super) fn allow_scope(
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    components: &[super::types::Component],
) -> no_mistakes_core::codebase::rules::allow_audit::CheckedScope {
    let files = components
        .iter()
        .map(|component| component.file.clone())
        .collect::<Vec<_>>();
    no_mistakes_core::codebase::rules::allow_audit::CheckedScope::new(root, Some(sources), &files)
}

#[cfg(test)]
mod tests;
