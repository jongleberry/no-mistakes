//! Aggregate-only suppression hygiene. Findings are appended after filtering.
mod analysis_gaps;
mod baseline;
use super::suppression::SuppressionDirective;
use super::{RuleFinding, SuppressedFinding};
mod consumed;
mod known_rules;
mod postgres;
mod scan;
mod scopes;
mod selector_exclusions;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{DisableDirectivePolicy, NoMistakesConfig};
use analysis_gaps::AnalysisGaps;
use anyhow::Result;
#[doc(hidden)]
pub use consumed::ConsumedDisableDirective;
use scan::{
    scan_scopes, DirectiveStatus, PreparedComment, INVALID_DISABLE_DIRECTIVE,
    UNUSED_DISABLE_DIRECTIVE,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Reuses the request inventory, source store, application scopes, and consumed
/// directive provenance. Never rediscovers files or parses a TS/JS program.
#[doc(hidden)]
pub fn audit(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    suppressed: &[SuppressedFinding],
) -> Result<Vec<RuleFinding>> {
    Ok(PreparedDisableDirectives::prepare(root, config, files, sources)?.findings(suppressed))
}

/// Comment metadata owned by the request, prepared before source inputs freeze.
#[doc(hidden)]
pub struct PreparedDisableDirectives {
    root: PathBuf,
    comments: Vec<PreparedComment>,
    read_failures: Vec<RuleFinding>,
    baseline_paths: BTreeSet<PathBuf>,
    selector_skipped: BTreeMap<PathBuf, BTreeSet<String>>,
}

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
        sources.guard_workflows(
            super::github_actions_runner_policy::workflows_needing_runner_document(
                root, config, files,
            )?,
        );
        let audit_hygiene = config.audits_disable_directives() && !config.rules.is_empty();
        let exclusions = selector_exclusions::SelectorExclusions::from_config(config);
        if let Some(session) = session {
            session.record_work("check.directive-selector-index-builds", 1);
        }
        let scopes = scopes::comment_scopes(
            root,
            config,
            files,
            audit_candidates,
            audit_hygiene,
            session,
            &exclusions,
        )?;
        let (comments, read_failures) =
            scan_scopes(root, &exclusions, &scopes, sources, audit_hygiene);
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
            read_failures,
            baseline_paths,
            selector_skipped,
        })
    }

    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.comments.is_empty()
    }

    /// Finalization only matches retained comments to consumed provenance.
    pub fn findings(&self, suppressed: &[SuppressedFinding]) -> Vec<RuleFinding> {
        let items = suppressed
            .iter()
            .map(|i| (i.source_file.as_str(), i.rule.as_str(), &i.directive));
        self.findings_for_locations(items, &AnalysisGaps::default())
    }

    /// Complete internal consumption, independent of deduplicated public findings.
    pub fn findings_from_consumed(
        &self,
        consumed: &[ConsumedDisableDirective],
    ) -> Vec<RuleFinding> {
        self.findings_excluding_incomplete(consumed, &AnalysisGaps::default())
    }

    fn findings_excluding_incomplete(
        &self,
        consumed: &[ConsumedDisableDirective],
        gaps: &AnalysisGaps,
    ) -> Vec<RuleFinding> {
        let items = consumed
            .iter()
            .map(|i| (i.source_file.as_str(), i.rule.as_str(), &i.directive));
        self.findings_for_locations(items, gaps)
    }

    fn findings_for_locations<'a>(
        &self,
        consumed: impl Iterator<Item = (&'a str, &'a str, &'a SuppressionDirective)>,
        gaps: &AnalysisGaps,
    ) -> Vec<RuleFinding> {
        let used: BTreeSet<_> = consumed
            .map(|(file, rule, directive)| {
                (
                    relative_slash_path(&self.root, Path::new(file)),
                    rule,
                    directive.clone(),
                )
            })
            .collect();
        let mut findings: Vec<_> = self.comments.iter().filter_map(|comment| {
            if matches!(comment.status, DirectiveStatus::Enabled) && gaps.contains(&comment.rule, &comment.file) { return None }
            if matches!(comment.status, DirectiveStatus::Enabled | DirectiveStatus::Disabled) && used.contains(&(comment.file.clone(), comment.rule.as_str(), comment.directive.clone())) { return None }
            let (rule, detail) = match comment.status {
                DirectiveStatus::Enabled => (UNUSED_DISABLE_DIRECTIVE, format!("directive for `{}` suppressed no findings in this invocation", comment.rule)),
                DirectiveStatus::Disabled => (INVALID_DISABLE_DIRECTIVE, format!("directive names disabled or out-of-scope rule `{}`", comment.rule)),
                DirectiveStatus::IneffectivePlacement => (INVALID_DISABLE_DIRECTIVE, format!("directive for `{}` in a Rust documentation comment cannot suppress findings; use a plain `//` comment instead", comment.rule)),
                DirectiveStatus::Unknown => (INVALID_DISABLE_DIRECTIVE, format!("directive names unknown rule `{}`", comment.rule)),
            };
            Some(RuleFinding { causes: Vec::new(),
                rule: rule.to_owned(), file: comment.file.clone(), line: comment.directive.line,
                message: format!("{detail}; remove or correct the comment so suppressions cannot hide stale rule intent"),
                import: None, target: Some(comment.rule.clone()), uncovered_lines: Vec::new()
            })
        }).collect();
        findings.extend(self.read_failures.iter().cloned());
        super::sort_findings(&mut findings);
        findings
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod scan_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod catalog_inventory_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod catalog_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod block_doc_tests;
