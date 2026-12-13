use super::deferred::DeferredDuplicateBodyAudit;
use super::known_rules::known_rule;
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::rules::source_access::read_failure;
use crate::codebase::rules::suppression::{SuppressionDirective, SuppressionDirectiveKind};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::{
    audit_directives_for_path, relative_slash_path, DisableDirective, SourceStore,
};
use crate::codebase::{analysis_session::AnalysisSession, rules::test_no_duplicate_bodies};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) const UNUSED_DISABLE_DIRECTIVE: &str = "unused-disable-directive";
pub(super) const INVALID_DISABLE_DIRECTIVE: &str = "invalid-disable-directive";

pub(super) struct PreparedComment {
    pub(super) file: String,
    pub(super) rule: String,
    pub(super) directive: SuppressionDirective,
    pub(super) status: DirectiveStatus,
}

pub(super) enum DirectiveStatus {
    Enabled,
    Disabled,
    Unknown,
    IneffectivePlacement,
}

pub(super) struct ScanResult {
    pub(super) comments: Vec<PreparedComment>,
    pub(super) read_failures: Vec<RuleFinding>,
    pub(super) deferred_duplicate_bodies: Vec<DeferredDuplicateBodyAudit>,
}

pub(super) fn scan_scopes(
    root: &Path,
    exclusions: &SelectorExclusions<'_>,
    scopes: &BTreeMap<PathBuf, FileCommentScope<'_>>,
    sources: &SourceStore,
    audit_hygiene: bool,
    session: Option<&AnalysisSession>,
    duplicate_body_paths: &BTreeSet<PathBuf>,
) -> ScanResult {
    let rule = test_no_duplicate_bodies::RULE_ID;
    let audits_duplicate_body = |scope: &FileCommentScope<'_>| {
        audit_hygiene
            && !scope.unknown_only
            && !exclusions.rules.contains(rule)
            && (!scope.selector_skipped.contains(rule) || scope.enabled.contains(rule))
    };
    sources.prepare_audit_duplicate_body_suppressions(
        scopes
            .iter()
            .filter(|(path, scope)| {
                !duplicate_body_paths.contains(*path) && audits_duplicate_body(scope)
            })
            .map(|(path, _)| path),
        session,
    );
    let per_file: Vec<_> = scopes
        .par_iter()
        .map(|(path, scope)| {
            if sources.workflow_is_guarded(path) {
                match sources.workflow_in_root(root, path) {
                    Ok(true) => {}
                    Ok(false) => return (Vec::new(), None, None),
                    Err(error) => {
                        return (
                            Vec::new(),
                            audit_hygiene.then(|| {
                                read_failure(root, path, UNUSED_DISABLE_DIRECTIVE, &error)
                            }),
                            None,
                        )
                    }
                }
            }
            let source = match sources.read_source_path(path) {
                Ok(source) => source,
                Err(error) => {
                    return (
                        Vec::new(),
                        audit_hygiene
                            .then(|| read_failure(root, path, UNUSED_DISABLE_DIRECTIVE, &error)),
                        None,
                    );
                }
            };
            let file = relative_slash_path(root, path);
            let defer_duplicate_body =
                duplicate_body_paths.contains(path) && audits_duplicate_body(scope);
            let deferred = (defer_duplicate_body
                && !scope.selector_skipped.contains(rule)
                && !scope.skipped.contains(rule)
                && sources
                    .suppressions_for_path(path)
                    .is_some_and(|comments| comments.has_javascript_directive()))
            .then(|| DeferredDuplicateBodyAudit {
                path: path.clone(),
                file: file.clone(),
                enabled: scope.enabled.contains(rule),
            });
            let javascript = (audits_duplicate_body(scope) && !defer_duplicate_body)
                .then(|| sources.duplicate_body_directive_source(path, session))
                .flatten();
            let comments = audit_directives_for_path(&source, path, javascript.as_deref())
                .into_iter()
                .filter_map(|(named, ineffective)| {
                    if (scope.duplicate_body_only && named.rule != rule)
                        || (defer_duplicate_body && named.rule == rule)
                    {
                        return None;
                    }
                    let omitted_integration = exclusions.omits_integration
                        && named.rule == "integration-test-no-mocks"
                        && !scope.enabled.contains(named.rule.as_str());
                    if omitted_integration || exclusions.rules.contains(named.rule.as_str()) {
                        return None;
                    }
                    let enabled = scope.enabled.contains(named.rule.as_str());
                    let ineffective_placement = audit_hygiene && ineffective && !scope.unknown_only;
                    if scope.selector_skipped.contains(named.rule.as_str())
                        && !(ineffective_placement && enabled)
                    {
                        return None;
                    }
                    let known = known_rule(&named.rule);
                    if scope.unknown_only && known {
                        return None;
                    }
                    let status = if ineffective_placement {
                        DirectiveStatus::IneffectivePlacement
                    } else if !known {
                        DirectiveStatus::Unknown
                    } else if !audit_hygiene {
                        return None;
                    } else if enabled {
                        DirectiveStatus::Enabled
                    } else if scope.skipped.contains(named.rule.as_str()) {
                        return None;
                    } else {
                        DirectiveStatus::Disabled
                    };
                    Some(PreparedComment {
                        file: file.clone(),
                        rule: named.rule,
                        directive: project(named.directive),
                        status,
                    })
                })
                .collect();
            (comments, None, deferred)
        })
        .collect();
    let mut comments = Vec::new();
    let mut read_failures = Vec::new();
    let mut deferred_duplicate_bodies = Vec::new();
    for (file_comments, failure, deferred) in per_file {
        comments.extend(file_comments);
        read_failures.extend(failure);
        deferred_duplicate_bodies.extend(deferred);
    }
    ScanResult {
        comments,
        read_failures,
        deferred_duplicate_bodies,
    }
}

pub(super) fn project(directive: DisableDirective) -> SuppressionDirective {
    let (kind, line) = match directive {
        DisableDirective::File { line } => (SuppressionDirectiveKind::File, line),
        DisableDirective::Line { line } => (SuppressionDirectiveKind::Line, line),
        DisableDirective::NextLine { line } => (SuppressionDirectiveKind::NextLine, line),
    };
    SuppressionDirective {
        kind,
        line: line as usize,
    }
}
