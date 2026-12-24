use super::{once_lock_slot, SourceStore};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::test_no_duplicate_bodies;
use crate::codebase::ts_source::{DisableCommentIndex, DisableDirective};
use dashmap::DashMap;
use no_mistakes_rule_kernel::source_access::reread_source;
use no_mistakes_rule_kernel::suppression::{
    SuppressionDirective, SuppressionIndex, SuppressionSources,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[path = "javascript_comments.rs"]
mod javascript_comments;

pub(super) type DisableCommentSlots =
    DashMap<PathBuf, Arc<OnceLock<Option<SharedDisableComments>>>>;
pub(crate) type SharedDisableComments = Arc<SourceDisableComments>;

pub struct SourceDisableComments {
    source: Arc<str>,
    path: PathBuf,
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    physical: DisableCommentIndex<Arc<str>>,
    has_javascript_directive: OnceLock<bool>,
    javascript: OnceLock<(Arc<str>, DisableCommentIndex<Arc<str>>)>,
}

impl SourceDisableComments {
    pub(crate) fn has_javascript_directive(&self) -> bool {
        *self
            .has_javascript_directive
            .get_or_init(|| javascript_comments::contains_directive(&self.path, &self.source))
    }

    fn javascript(
        &self,
        session: Option<&AnalysisSession>,
    ) -> Option<&(Arc<str>, DisableCommentIndex<Arc<str>>)> {
        if let Some(projected) = self.javascript.get() {
            return Some(projected);
        }
        if !self.has_javascript_directive() {
            return None;
        }
        Some(self.javascript.get_or_init(|| {
            let fallback;
            let session = if let Some(session) = session {
                session
            } else {
                fallback = AnalysisSession::new(self.observer.clone());
                &fallback
            };
            let source = javascript_comments::project(session, &self.path, &self.source);
            self.javascript_index(source)
        }))
    }

    fn javascript_index(&self, source: Arc<str>) -> (Arc<str>, DisableCommentIndex<Arc<str>>) {
        let index = DisableCommentIndex::new_observed(Arc::clone(&source), self.observer.clone())
            .with_lexical_next_line();
        (source, index)
    }

    fn index_for_rule(&self, rule: &str) -> &DisableCommentIndex<Arc<str>> {
        if rule == test_no_duplicate_bodies::RULE_ID {
            if let Some((_, index)) = self.javascript(None) {
                return index;
            }
        }
        &self.physical
    }

    pub(crate) fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        self.index_for_rule(rule).matching(rule, line, track_quotes)
    }

    pub(crate) fn line_reason(
        &self,
        rule: &str,
        line: u32,
        track_quotes: bool,
    ) -> Option<(String, SuppressionDirective)> {
        self.index_for_rule(rule)
            .line_reason(rule, line, track_quotes)
    }

    pub(crate) fn directive_reason(
        &self,
        rule: &str,
        directive: &SuppressionDirective,
        track_quotes: bool,
    ) -> Option<String> {
        self.index_for_rule(rule)
            .directive_reason(rule, directive, track_quotes)
    }
}

impl SuppressionIndex for SourceDisableComments {
    fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        self.matching(rule, line, track_quotes)
    }
}

impl SourceStore {
    pub(crate) fn project_duplicate_body_directives(
        path: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
        panicked: bool,
    ) -> Option<Arc<str>> {
        javascript_comments::contains_directive(path, source)
            .then(|| javascript_comments::project_parsed(source, (!panicked).then_some(program)))
    }

    pub(crate) fn cache_duplicate_body_directives(&self, path: &Path, source: &Arc<str>) {
        if let Some(comments) = self.suppressions_for_path(path) {
            comments
                .javascript
                .get_or_init(|| comments.javascript_index(Arc::clone(source)));
        }
    }

    pub(crate) fn duplicate_body_directive_source(
        &self,
        path: &Path,
        session: Option<&AnalysisSession>,
    ) -> Option<Arc<str>> {
        let comments = self.suppressions_for_path(path)?;
        comments
            .javascript(session)
            .map(|(source, _)| Arc::clone(source))
    }

    pub(crate) fn suppressions_for_path(&self, path: &Path) -> Option<SharedDisableComments> {
        let normalized = super::super::normalize_discovery_path(path);
        let slots = self.disable_comments.get_or_init(DashMap::new);
        let slot = once_lock_slot(slots, normalized.clone());
        slot.get_or_init(|| {
            reread_source(self, path).map(|source| {
                Arc::new(SourceDisableComments {
                    physical: DisableCommentIndex::new_observed(
                        Arc::clone(&source),
                        self.observer.clone(),
                    ),
                    source,
                    path: normalized,
                    observer: self.observer.clone(),
                    has_javascript_directive: OnceLock::new(),
                    javascript: OnceLock::new(),
                })
            })
        })
        .clone()
    }
}

impl SuppressionSources for SourceStore {
    type Index = SharedDisableComments;

    fn load_index(&self, root: &Path, candidate: &Path, is_absolute: bool) -> Option<Self::Index> {
        if self.workflow_is_guarded(candidate)
            && !self.workflow_in_root(root, candidate).unwrap_or(false)
        {
            return None;
        }
        let path = if is_absolute {
            self.trusted_regular_path(candidate)
        } else {
            self.validated_regular_path(root, candidate)
        }?;
        self.suppressions_for_path(&path)
    }

    const ALLOW_ABSOLUTE_PATHS: bool = true;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "disable_comments_tests.rs"]
mod tests;
