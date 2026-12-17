use super::allow::{selector_file, AllowAudits};
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(super) struct SelectorMatch<'a> {
    pub include: &'a super::GlobMatcher,
    pub include_empty: bool,
    pub exclude: &'a super::GlobMatcher,
}

pub(super) fn finish_findings(
    audits: &AllowAudits,
    root: &Path,
    project_root: &Path,
    matchers: SelectorMatch<'_>,
    scope: &crate::codebase::rules::allow_audit::CheckedScope,
    selected: &super::super::source_failures::SourceFailures<'_>,
    catalog: &super::super::source_failures::SourceFailures<'_>,
) -> Vec<crate::codebase::rules::RuleFinding> {
    let SelectorMatch {
        include,
        include_empty,
        exclude,
    } = matchers;
    let mut findings = audits.components.finish_files(
        |index| {
            let key = audits.component_key(index);
            let file = key.rsplit_once('#').map_or(key.as_str(), |(file, _)| file);
            let resolved = crate::codebase::ts_resolver::normalize_path(
                &crate::config::resolve(project_root, Path::new(file)),
            );
            !catalog.failed()
                && scope.exact(&relative_slash_path(root, &resolved))
                && !selected.failed_file(&resolved)
        },
        |index| {
            selector_file(
                root,
                project_root,
                &audits.component_key(index),
                true,
                include,
                include_empty,
                exclude,
            )
        },
        |index| audits.component_key(index),
    );
    findings.extend(audits.files.finish_files(
        |index| {
            let pattern = audits.file_pattern(index);
            !catalog.failed()
                && scope.glob(&relative_slash_path(
                    root,
                    &crate::config::resolve(project_root, Path::new(&pattern)),
                ))
        },
        |index| {
            selector_file(
                root,
                project_root,
                &audits.file_pattern(index),
                false,
                include,
                include_empty,
                exclude,
            )
        },
        |index| audits.file_pattern(index),
    ));
    findings
}

pub(super) fn mark_unanalyzable_files(
    audits: &AllowAudits,
    root: &Path,
    project_root: &Path,
    findings: &[crate::codebase::rules::RuleFinding],
    filter: &crate::codebase::rules::path_filter::RulePathFilter,
) {
    for finding in findings {
        let file = crate::config::resolve(root, Path::new(&finding.file));
        if !filter.is_match(&file) {
            continue;
        }
        let project_file = relative_slash_path(project_root, &file);
        for index in audits.file_matches(&project_file) {
            audits.mark_file(index);
        }
    }
}
