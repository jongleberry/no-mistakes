use super::deferred::{
    prepared_duplicate_bodies, DeferredDuplicateBodyAudit, DeferredJavascriptAudit,
};
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use super::status::{PreparedComment, RuleStatus};
use crate::codebase::rules::source_access::read_failure;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::codebase::{analysis_session::AnalysisSession, rules::test_no_duplicate_bodies};
use no_mistakes_ts_facts::extract::is_indexable;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) const UNUSED_DISABLE_DIRECTIVE: &str = "unused-disable-directive";
pub(super) const INVALID_DISABLE_DIRECTIVE: &str = "invalid-disable-directive";

pub(super) struct ScanResult {
    pub(super) comments: Vec<PreparedComment>,
    pub(super) read_failures: Vec<RuleFinding>,
    pub(super) deferred_duplicate_bodies: Vec<DeferredDuplicateBodyAudit>,
    pub(super) deferred_javascript: Vec<DeferredJavascriptAudit>,
}

#[derive(Default)]
struct FileScan {
    comments: Vec<PreparedComment>,
    failure: Option<RuleFinding>,
    duplicate_body: Option<DeferredDuplicateBodyAudit>,
    javascript: Option<DeferredJavascriptAudit>,
}

impl FileScan {
    fn failed(failure: Option<RuleFinding>) -> Self {
        Self {
            failure,
            ..Self::default()
        }
    }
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
            let failed = |error: &_| {
                FileScan::failed(
                    audit_hygiene
                        .then(|| read_failure(root, path, UNUSED_DISABLE_DIRECTIVE, error)),
                )
            };
            if sources.workflow_is_guarded(path) {
                match sources.workflow_in_root(root, path) {
                    Ok(true) => {}
                    Ok(false) => return FileScan::default(),
                    Err(error) => return failed(&error),
                }
            }
            if let Err(error) = sources.read_suppression_source_outcome(path) {
                // An intentional omission has no directives to audit or encoding to repair.
                if sources.skipped_source(path) {
                    return FileScan::default();
                }
                return failed(&error);
            }
            let Some(comments) = sources.suppressions_for_path(path) else {
                return FileScan::default();
            };
            let file = relative_slash_path(root, path);
            let audits_duplicates = audits_duplicate_body(scope);
            let defer_duplicate_body = duplicate_body_paths.contains(path) && audits_duplicates;
            // This rule numbers its lines by JavaScript's own line breaks.
            let own_lines = audits_duplicates && comments.has_javascript_directive();
            let own_status = RuleStatus::new(rule, scope, exclusions, audit_hygiene);
            let duplicate_body = (defer_duplicate_body && own_lines && !own_status.is_silent())
                .then(|| DeferredDuplicateBodyAudit {
                    path: path.clone(),
                    file: file.clone(),
                    status: own_status.clone(),
                });
            let statuses: BTreeMap<_, _> = comments
                .possible_rules()
                .into_iter()
                .filter(|name| !(own_lines && *name == rule))
                .map(|name| {
                    let status = RuleStatus::new(name, scope, exclusions, audit_hygiene);
                    (name.to_owned(), status)
                })
                .filter(|(_, status)| !status.is_silent())
                .collect();
            let mut found = Vec::new();
            if own_lines && !defer_duplicate_body {
                let own = sources.duplicate_body_directives(path, session);
                found.extend(prepared_duplicate_bodies(own.as_deref(), &file, own_status));
            }
            let mut javascript = None;
            if !statuses.is_empty() {
                let pending = DeferredJavascriptAudit {
                    path: path.clone(),
                    file,
                    statuses,
                };
                // The shared fact pass may still parse this file.
                if session.is_some() && is_indexable(path) {
                    javascript = Some(pending);
                } else {
                    found.extend(pending.complete(sources, session));
                }
            }
            FileScan {
                comments: found,
                failure: None,
                duplicate_body,
                javascript,
            }
        })
        .collect();
    let mut comments = Vec::new();
    let mut read_failures = Vec::new();
    let mut deferred_duplicate_bodies = Vec::new();
    let mut deferred_javascript = Vec::new();
    for file in per_file {
        comments.extend(file.comments);
        read_failures.extend(file.failure);
        deferred_duplicate_bodies.extend(file.duplicate_body);
        deferred_javascript.extend(file.javascript);
    }
    ScanResult {
        comments,
        read_failures,
        deferred_duplicate_bodies,
        deferred_javascript,
    }
}
