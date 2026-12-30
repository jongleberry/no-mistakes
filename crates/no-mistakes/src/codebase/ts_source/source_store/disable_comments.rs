use super::{once_lock_slot, SourceStore};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{
    covering_host_directive, project_directive, DisableCommentIndex, DisableDirective,
    HostDirective,
};
use dashmap::DashMap;
use no_mistakes_rule_kernel::suppression::{
    SuppressionDirective, SuppressionIndex, SuppressionSources,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[path = "host_directives.rs"]
mod host_directives;
#[path = "javascript_comments.rs"]
mod javascript_comments;
#[path = "rule_queries.rs"]
mod rule_queries;
use host_directives::HostSlots;
use javascript_comments::own_directive_reason;

pub(super) type DisableCommentSlots =
    DashMap<PathBuf, Arc<OnceLock<Option<SharedDisableComments>>>>;
pub(crate) type SharedDisableComments = Arc<SourceDisableComments>;

pub struct SourceDisableComments {
    source: Arc<str>,
    path: PathBuf,
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    physical: DisableCommentIndex<Arc<str>>,
    complexity_lines: OnceLock<std::collections::BTreeMap<u32, [Option<u32>; 2]>>,
    host: HostSlots,
    has_javascript_directive: OnceLock<bool>,
    javascript: OnceLock<Arc<[HostDirective]>>,
}

impl SourceDisableComments {
    /// For SQL that a caller passes as text instead of a file.
    #[doc(hidden)]
    pub fn for_sql(source: &str) -> Self {
        Self::for_text(source.into(), PathBuf::from("input.sql"))
    }

    /// For text that no source store holds.
    pub(crate) fn for_text(source: Arc<str>, path: PathBuf) -> Self {
        Self::new(source, path, None)
    }

    fn new(
        source: Arc<str>,
        path: PathBuf,
        observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    ) -> Self {
        Self {
            physical: DisableCommentIndex::new_observed(Arc::clone(&source), observer.clone()),
            source,
            path,
            observer,
            complexity_lines: OnceLock::new(),
            host: HostSlots::default(),
            has_javascript_directive: OnceLock::new(),
            javascript: OnceLock::new(),
        }
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
    pub(super) fn cached_source(&self) -> &Arc<str> {
        &self.source
    }

    pub fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        let lookup = |line| match self.own_directives(rule) {
            Some(found) => covering_host_directive(found, rule, line).map(|item| item.directive),
            None => self.host_matching(rule, line, track_quotes),
        };
        lookup(line).or_else(|| {
            if rule != "complexity" {
                return None;
            }
            let other = self.complexity_lines.get()?.get(&line?)?;
            other.iter().flatten().find_map(|line| {
                lookup(Some(*line)).filter(|d| matches!(d, DisableDirective::NextLine { .. }))
            })
        })
    }

    pub(crate) fn record_complexity_lines(
        &self,
        functions: &[no_mistakes_metrics::FunctionComplexity],
    ) {
        self.complexity_lines.get_or_init(|| {
            functions
                .iter()
                .filter(|f| f.alternate_lines.iter().any(Option::is_some))
                .map(|f| (f.start_line, f.alternate_lines))
                .collect()
        });
    }

    #[doc(hidden)]
    pub fn line_reason(
        &self,
        rule: &str,
        line: u32,
        track_quotes: bool,
    ) -> Option<(String, SuppressionDirective)> {
        let directive = project_directive(self.matching(rule, Some(line), track_quotes)?);
        let reason = self.directive_reason(rule, &directive, track_quotes)?;
        Some((reason, directive))
    }

    pub(crate) fn directive_reason(
        &self,
        rule: &str,
        directive: &SuppressionDirective,
        track_quotes: bool,
    ) -> Option<String> {
        match self.own_directives(rule) {
            Some(found) => own_directive_reason(found, rule, directive),
            None => self.host_directive_reason(rule, directive, track_quotes),
        }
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
    /// Hands over the directives that the shared fact pass read, so that suppression
    /// parses none of those files again, with or without an audit.
    pub(crate) fn adopt_javascript_directives(&self, session: &AnalysisSession) {
        session.each_javascript_directives(|path, source, found| {
            if let Some(comments) = self.suppressions_for_path(path) {
                comments.adopt_host_directives(source, found);
            }
        });
    }

    #[doc(hidden)]
    pub fn suppressions_for_path(&self, path: &Path) -> Option<Arc<SourceDisableComments>> {
        let normalized = super::super::normalize_discovery_path(path);
        let slots = self.disable_comments.get_or_init(DashMap::new);
        let slot = once_lock_slot(slots, normalized.clone());
        slot.get_or_init(|| {
            self.read_suppression_source(path).map(|source| {
                Arc::new(SourceDisableComments::new(
                    source,
                    normalized,
                    self.observer.clone(),
                ))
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
