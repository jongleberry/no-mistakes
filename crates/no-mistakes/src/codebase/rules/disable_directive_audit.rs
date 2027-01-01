//! Aggregate-only suppression hygiene. Findings are appended after filtering.
#[doc(hidden)]
pub mod analysis_gaps;
mod baseline;
use super::suppression::SuppressionDirective;
use super::{RuleFinding, SuppressedFinding};
mod consumed;
mod deferred;
mod eslint_plugin_rules;
mod known_rules;
#[doc(hidden)]
pub use known_rules::known_rule;
#[doc(hidden)]
pub mod postgres;
mod prepare;
mod scan;
mod scopes;
mod selector_exclusions;
mod status;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{DisableDirectivePolicy, NoMistakesConfig};
use analysis_gaps::AnalysisGaps;
use anyhow::Result;
#[doc(hidden)]
pub use consumed::ConsumedDisableDirective;
use deferred::{DeferredDuplicateBodyAudit, DeferredJavascriptAudit};
use scan::{INVALID_DISABLE_DIRECTIVE, UNUSED_DISABLE_DIRECTIVE};
use status::{DirectiveStatus, PreparedComment};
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

type SharedRules = std::sync::Arc<BTreeSet<String>>;

/// Comment metadata owned by the request, prepared before source inputs freeze.
#[doc(hidden)]
pub struct PreparedDisableDirectives {
    root: PathBuf,
    comments: Vec<PreparedComment>,
    deferred_duplicate_bodies: Vec<DeferredDuplicateBodyAudit>,
    deferred_javascript: Vec<DeferredJavascriptAudit>,
    read_failures: Vec<RuleFinding>,
    baseline_paths: BTreeSet<PathBuf>,
    selector_skipped: BTreeMap<PathBuf, SharedRules>,
}

#[doc(hidden)]
pub struct DirectiveAudit {
    pub template_hints: BTreeSet<(String, String, usize)>,
    pub findings: Vec<RuleFinding>,
    pub incomplete_unused_paths: BTreeSet<PathBuf>,
}

impl PreparedDisableDirectives {
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.comments.is_empty()
            && self.deferred_duplicate_bodies.is_empty()
            && self.deferred_javascript.is_empty()
    }

    /// Finalization only matches retained comments to consumed provenance.
    pub fn findings(&self, suppressed: &[SuppressedFinding]) -> Vec<RuleFinding> {
        let items = suppressed
            .iter()
            .map(|i| (i.source_file.as_str(), i.rule.as_str(), &i.directive));
        self.audit_locations(items, &AnalysisGaps::default())
            .findings
    }

    #[doc(hidden)]
    pub fn audit_locations<'a>(
        &self,
        consumed: impl Iterator<Item = (&'a str, &'a str, &'a SuppressionDirective)>,
        gaps: &AnalysisGaps,
    ) -> DirectiveAudit {
        let used: BTreeSet<_> = consumed
            .map(|(file, rule, directive)| {
                (
                    relative_slash_path(&self.root, Path::new(file)),
                    rule,
                    directive.clone(),
                )
            })
            .collect();
        let mut incomplete_unused_paths = BTreeSet::new();
        let mut findings: Vec<_> = self.comments.iter().filter_map(|comment| {
            if matches!(comment.status, DirectiveStatus::Enabled | DirectiveStatus::Disabled) && used.contains(&(comment.file.clone(), comment.rule.as_str(), comment.directive.clone())) { return None }
            if matches!(comment.status, DirectiveStatus::Enabled) && (gaps.contains(&comment.rule, &comment.file)
                || comment.consumers.iter().any(|id| gaps.contains(id, &comment.file))) {
                incomplete_unused_paths.insert(crate::config::resolve(&self.root, Path::new(&comment.file)));
                return None;
            }
            let (rule, detail) = match comment.status {
                DirectiveStatus::Enabled => (UNUSED_DISABLE_DIRECTIVE, format!("directive for `{}` suppressed no findings in this invocation", comment.rule)),
                DirectiveStatus::Disabled => (INVALID_DISABLE_DIRECTIVE, format!("directive names disabled or out-of-scope rule `{}`", comment.rule)),
                DirectiveStatus::IneffectivePlacement(reason) => (INVALID_DISABLE_DIRECTIVE, format!("directive for `{}` {}", comment.rule, reason.detail())),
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
        DirectiveAudit {
            template_hints: BTreeSet::new(),
            findings,
            incomplete_unused_paths,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod scan_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod scopes_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod catalog_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod block_doc_tests;

#[cfg(feature = "test-support")]
impl PreparedDisableDirectives {
    pub fn baseline_paths_for_test(&self) -> &BTreeSet<PathBuf> {
        &self.baseline_paths
    }
}
