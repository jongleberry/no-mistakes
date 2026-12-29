use super::{GlobMatcher, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn check_with_resolver(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    resolvers: super::types::Resolvers<'_>,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::runner::check_diagnostics_with_resolver(
        root,
        config,
        shared,
        resolvers,
        inferred_roots,
        defer_suppression,
        (sources, None),
    )
    .map(|diagnostics| diagnostics.findings)
}

pub(super) fn append_unanalyzable(
    diagnostics: &mut AnalysisDiagnostics,
    findings: Vec<RuleFinding>,
    root: &Path,
    project_root: &Path,
    rule_filter: &RulePathFilter,
    allow_files: &GlobMatcher,
    policy: Unanalyzable,
) {
    for finding in findings {
        let file = no_mistakes_core::config::resolve(root, Path::new(&finding.file));
        let project_file =
            no_mistakes_core::codebase::ts_source::relative_slash_path(project_root, &file);
        if rule_filter.is_match(&file) && !allow_files.is_match(&project_file) {
            diagnostics.unanalyzable(policy, finding);
        }
    }
}

/// Render only prepared error text; the source identity remains request-owned.
pub(super) fn malformed_finding(root: &Path, path: &Path, error: &str, kind: &str) -> RuleFinding {
    let file = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
    let cause = error.lines().next().unwrap_or("").trim();
    let cause = cause.replace(&path.display().to_string(), &file);
    let detail = if cause.is_empty() {
        String::new()
    } else {
        format!(" ({cause})")
    };
    RuleFinding { causes: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file,
        line: 1,
        message: format!("{kind} could not be analyzed{detail}, so Storybook coverage is incomplete. Fix the source syntax or read error and rerun the check, or narrow the configured component/story input scope."),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}

pub(super) fn malformed_stories(
    root: &Path,
    shared: &CheckFactMap,
    stories: &std::collections::BTreeSet<std::path::PathBuf>,
    defer_suppression: bool,
) -> (Option<std::path::PathBuf>, Vec<RuleFinding>) {
    let mut first_failed = None;
    let mut findings = Vec::new();
    for path in stories {
        let Some(error) = shared
            .ts
            .get(path)
            .and_then(|facts| facts.parse_error.as_deref())
        else {
            continue;
        };
        // A suppressed diagnostic cannot restore facts hidden by a parse/read error.
        first_failed.get_or_insert_with(|| path.clone());
        if !defer_suppression && story_suppressed(shared, path) {
            continue;
        }
        findings.push(malformed_finding(
            root,
            path,
            error,
            "Selected Storybook story",
        ));
    }
    (first_failed, findings)
}

pub(super) fn visible_story_error(
    root: &Path,
    project_root: &Path,
    shared: &CheckFactMap,
    findings: &[RuleFinding],
    filter: &RulePathFilter,
    allow: &GlobMatcher,
) -> bool {
    findings.iter().any(|finding| {
        let path = no_mistakes_core::config::resolve(root, Path::new(&finding.file));
        filter.is_match(&path)
            && !allow.is_match(&no_mistakes_core::codebase::ts_source::relative_slash_path(
                project_root,
                &path,
            ))
            && !story_suppressed(shared, &path)
    })
}

pub(super) fn incomplete_component(
    root: &Path,
    component: super::types::Component,
    failed_file: &Path,
    is_story: bool,
) -> RuleFinding {
    let failed = no_mistakes_core::codebase::ts_source::relative_slash_path(root, failed_file);
    let subject = if is_story {
        format!("selected story `{failed}`")
    } else {
        format!("`{failed}`")
    };
    RuleFinding { causes: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file: component.repo_file,
        line: component.line,
        message: format!("Storybook coverage of `{}` is unknown because {subject} could not be analyzed. Fix the syntax or read error in `{failed}` and rerun the check to establish coverage, or add a documented component exemption.", component.export_name),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}

fn story_suppressed(shared: &CheckFactMap, path: &Path) -> bool {
    shared
        .ts
        .get(path)
        .and_then(|facts| facts.source.as_deref())
        .is_some_and(|source| {
            no_mistakes_core::codebase::ts_source::has_disable_file_comment(source, super::RULE_ID)
                || no_mistakes_core::codebase::ts_source::has_disable_line_comment(
                    source,
                    1,
                    super::RULE_ID,
                )
        })
}

#[cfg(test)]
mod tests;
