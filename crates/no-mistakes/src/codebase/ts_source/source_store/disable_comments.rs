use super::{once_lock_slot, SourceStore};
use crate::codebase::rules::test_no_duplicate_bodies;
use crate::codebase::ts_source::{DisableCommentIndex, DisableDirective};
use dashmap::DashMap;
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
    javascript: OnceLock<(Arc<str>, DisableCommentIndex<Arc<str>>)>,
}

impl SourceDisableComments {
    fn javascript(&self) -> Option<&(Arc<str>, DisableCommentIndex<Arc<str>>)> {
        if !javascript_comments::contains_directive(&self.path, &self.source) {
            return None;
        }
        Some(self.javascript.get_or_init(|| {
            let source = javascript_comments::project(&self.path, &self.source);
            let index =
                DisableCommentIndex::new_observed(Arc::clone(&source), self.observer.clone())
                    .with_lexical_next_line();
            (source, index)
        }))
    }

    fn index_for_rule(&self, rule: &str) -> &DisableCommentIndex<Arc<str>> {
        if rule == test_no_duplicate_bodies::RULE_ID {
            if let Some((_, index)) = self.javascript() {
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
    #[doc(hidden)]
    pub fn prepare_duplicate_body_suppressions<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a PathBuf>,
    ) {
        use rayon::prelude::*;
        let paths: Vec<_> = paths.into_iter().collect();
        let with_directives: Vec<_> = paths
            .into_par_iter()
            .filter(|path| no_mistakes_ts_facts::extract::is_indexable(path))
            .filter_map(|path| {
                let source = self.read_source_path(path).ok()?;
                javascript_comments::contains_directive(path, &source).then_some(path)
            })
            .collect();
        // The fact collector reuses programs cached on the preparing thread.
        for path in with_directives {
            self.duplicate_body_directive_source(path);
        }
    }

    pub(crate) fn duplicate_body_directive_source(&self, path: &Path) -> Option<Arc<str>> {
        let source = self.read_source_path(path).ok()?;
        if !javascript_comments::contains_directive(path, &source) {
            return None;
        }
        let comments = self.suppressions_for_path(path)?;
        comments.javascript().map(|(source, _)| Arc::clone(source))
    }

    pub(crate) fn suppressions_for_path(&self, path: &Path) -> Option<SharedDisableComments> {
        let normalized = super::super::normalize_discovery_path(path);
        let slots = self.disable_comments.get_or_init(DashMap::new);
        let slot = once_lock_slot(slots, normalized.clone());
        slot.get_or_init(|| {
            self.read_source_path(path).ok().map(|source| {
                Arc::new(SourceDisableComments {
                    physical: DisableCommentIndex::new_observed(
                        Arc::clone(&source),
                        self.observer.clone(),
                    ),
                    source,
                    path: normalized,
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
