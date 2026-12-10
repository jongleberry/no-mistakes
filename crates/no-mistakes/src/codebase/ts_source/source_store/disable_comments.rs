use super::{once_lock_slot, SourceStore};
use crate::codebase::rules::test_no_duplicate_bodies;
use crate::codebase::ts_source::{DisableCommentIndex, DisableDirective};
use dashmap::DashMap;
use no_mistakes_rule_kernel::suppression::{
    SuppressionDirective, SuppressionIndex, SuppressionSources,
};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type DisableCommentSlots =
    DashMap<PathBuf, Arc<OnceLock<Option<SharedDisableComments>>>>;
pub(crate) type SharedDisableComments = Arc<SourceDisableComments>;

pub struct SourceDisableComments {
    source: Arc<str>,
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    physical: DisableCommentIndex<Arc<str>>,
    javascript: OnceLock<Option<DisableCommentIndex<Arc<str>>>>,
}

impl SourceDisableComments {
    fn index_for_rule(&self, rule: &str) -> &DisableCommentIndex<Arc<str>> {
        if rule == test_no_duplicate_bodies::RULE_ID {
            let normalized = self.javascript.get_or_init(|| {
                let Cow::Owned(source) = crate::text::normalize_js_line_breaks(&self.source) else {
                    return None;
                };
                Some(DisableCommentIndex::new_observed(
                    source.into(),
                    self.observer.clone(),
                ))
            });
            return normalized.as_ref().unwrap_or(&self.physical);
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
    pub(crate) fn suppressions_for_path(&self, path: &Path) -> Option<SharedDisableComments> {
        let normalized = super::super::normalize_discovery_path(path);
        let slots = self.disable_comments.get_or_init(DashMap::new);
        let slot = once_lock_slot(slots, normalized);
        slot.get_or_init(|| {
            self.read_source_path(path).ok().map(|source| {
                Arc::new(SourceDisableComments {
                    physical: DisableCommentIndex::new_observed(
                        Arc::clone(&source),
                        self.observer.clone(),
                    ),
                    source,
                    observer: self.observer.clone(),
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
