use super::{scan, scopes, selector_exclusions, PreparedDisableDirectives};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{DisableDirectivePolicy, NoMistakesConfig};
use anyhow::Result;
use rayon::prelude::*;
use scan::scan_scopes;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

impl PreparedDisableDirectives {
    pub fn prepare(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
    ) -> Result<Self> {
        Self::prepare_with_session(root, config, files, &[], sources, None)
    }

    #[doc(hidden)]
    pub fn prepare_with_session(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        audit_candidates: &[PathBuf],
        sources: &SourceStore,
        session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        Self::prepare_with_deferred_duplicate_bodies(
            root,
            config,
            files,
            audit_candidates,
            sources,
            session,
            &BTreeSet::new(),
        )
    }

    #[doc(hidden)]
    pub fn prepare_with_deferred_duplicate_bodies(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        audit_candidates: &[PathBuf],
        sources: &SourceStore,
        session: Option<&AnalysisSession>,
        duplicate_body_paths: &BTreeSet<PathBuf>,
    ) -> Result<Self> {
        sources.guard_workflows(
            super::super::github_actions_runner_policy::workflows_needing_runner_document(
                root, config, files, sources,
            )?,
        );
        let audit_hygiene = config.audits_disable_directives() && !config.rules.is_empty();
        let exclusions = selector_exclusions::SelectorExclusions::from_config(config);
        if let Some(session) = session {
            session.record_work("check.directive-selector-index-builds", 1);
        }
        let mut scopes = scopes::comment_scopes(
            root,
            config,
            files,
            audit_candidates,
            audit_hygiene,
            session,
            &exclusions,
        )?;
        // Supplemental test files can live outside the parent Git inventory.
        // Only the requesting rule owns their suppression scope.
        for path in duplicate_body_paths {
            if scopes.contains_key(path) {
                continue;
            }
            let scope = scopes.entry(path.clone()).or_default();
            scope.duplicate_body_only = true;
            if audit_hygiene {
                scope
                    .enabled
                    .insert(super::super::test_no_duplicate_bodies::RULE_ID);
            }
        }
        let scan::ScanResult {
            comments,
            read_failures,
            deferred_duplicate_bodies,
            deferred_javascript,
        } = scan_scopes(
            root,
            &exclusions,
            &scopes,
            sources,
            audit_hygiene,
            session,
            duplicate_body_paths,
        );
        let selector_skipped = scopes::selector_skipped_paths(&scopes);
        let baseline_paths = if config.baseline_ratchet.is_some()
            && config.report_unused_disable_directives != DisableDirectivePolicy::Report
        {
            let failed: BTreeSet<_> = read_failures
                .iter()
                .map(|finding| crate::config::resolve(root, Path::new(&finding.file)))
                .collect();
            scopes
                .keys()
                .filter(|path| {
                    !failed.contains(*path)
                        && (!sources.workflow_is_guarded(path)
                            || sources.workflow_in_root(root, path).unwrap_or(false))
                })
                .cloned()
                .collect()
        } else {
            BTreeSet::new()
        };
        Ok(Self {
            root: root.to_path_buf(),
            comments,
            deferred_duplicate_bodies,
            deferred_javascript,
            read_failures,
            baseline_paths,
            selector_skipped,
        })
    }

    /// Complete the audit during preparation, after the shared fact pass has read
    /// the comments of the JavaScript files that it parsed.
    #[doc(hidden)]
    pub fn complete_deferred_audit(
        &mut self,
        sources: &SourceStore,
        session: &AnalysisSession,
    ) -> Result<()> {
        sources.adopt_javascript_directives(session);
        let duplicate_bodies = std::mem::take(&mut self.deferred_duplicate_bodies);
        self.complete_pending(duplicate_bodies, |item| item.complete(sources, session))?;
        let javascript = std::mem::take(&mut self.deferred_javascript);
        self.complete_pending(javascript, |item| item.complete(sources, Some(session)))
    }

    fn complete_pending<T: Send>(
        &mut self,
        pending: Vec<T>,
        complete: impl Fn(T) -> Vec<super::PreparedComment> + Sync,
    ) -> Result<()> {
        crate::invocation::check_timeout()?;
        if pending.is_empty() {
            return Ok(());
        }
        self.comments.par_extend(
            pending
                .into_par_iter()
                .map(|item| {
                    crate::invocation::check_timeout()
                        .ok()
                        .map(|()| complete(item))
                })
                .while_some()
                .flatten(),
        );
        crate::invocation::check_timeout()
    }
}
