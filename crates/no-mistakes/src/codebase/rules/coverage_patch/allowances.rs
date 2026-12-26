//! Allowances that excuse nothing: unused inline `exceptions`, and rows of deleted files in both lists.

use super::RULE_ID;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{cmp_os_str_paths, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::{
    read_baseline_file, BaselineEntry, BaselineFile, BaselineIndex,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::coverage_patch::{CoveragePatchRuleOptions, FileCoverage, TARGET};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct Allowances<'a> {
    /// Absent when Git tracks nothing here. A file missing from such a copy may still exist in the
    /// repository.
    git_index: Option<Arc<Vec<PathBuf>>>,
    exceptions: &'a [BaselineEntry],
    inline: AllowAudit,
    committed: Option<(BaselineFile, AllowAudit)>,
}

impl<'a> Allowances<'a> {
    /// `adds_lines` says whether the diff has lines to judge, which needs the baseline file.
    pub(super) fn read(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        options: &'a CoveragePatchRuleOptions,
        sources: &SourceStore,
        session: Option<&AnalysisSession>,
        adds_lines: bool,
    ) -> Result<Self> {
        let git_index = session
            .map(|session| session.visible_paths(root))
            .filter(|paths| paths.git_index_available_for(root))
            .map(|paths| paths.git_index_paths_for(root))
            .filter(|index| !index.is_empty());
        let audit = |option, rows: &[BaselineEntry]| {
            AllowAudit::new_files(root, config, rule, Some(sources), option, rows.len())
        };
        let committed = match options.baseline_file.as_deref() {
            Some(file) if adds_lines || has_rows_to_judge(root, file, git_index.as_deref()) => {
                let saved = read_baseline_file(root, RULE_ID, file, sources)?;
                let audit = audit("baselineFile", &saved.entries).in_baseline(root, file, sources);
                Some((saved, audit))
            }
            _ => None,
        };
        Ok(Self {
            git_index,
            exceptions: &options.exceptions,
            inline: audit("exceptions", &options.exceptions),
            committed,
        })
    }

    pub(super) fn index(&self) -> Result<BaselineIndex> {
        let saved = self.committed.as_ref().map(|(saved, _)| saved);
        BaselineIndex::build(RULE_ID, saved, self.exceptions)
    }

    pub(super) fn mark_used(&self, counts: &FileCoverage<'_>) {
        let row = |row: &BaselineEntry| row.file == counts.file() && row.symbol == TARGET;
        if let Some(index) = self.exceptions.iter().position(row) {
            self.inline.usage.mark(index);
        }
    }

    /// `judged` says whether complete evidence for a changed file covers its inline exception.
    pub(super) fn findings(&self, judged: impl Fn(&str) -> bool) -> Vec<RuleFinding> {
        let selector = |row: &BaselineEntry| format!("{}#{}", row.file, row.symbol);
        let mut findings = self.inline.finish(
            |index| {
                let file = &self.exceptions[index].file;
                self.is_deleted(&self.inline, file) || judged(file)
            },
            |index| selector(&self.exceptions[index]),
        );
        if let Some((saved, audit)) = &self.committed {
            findings.extend(audit.finish(
                |index| self.is_deleted(audit, &saved.entries[index].file),
                |index| selector(&saved.entries[index]),
            ));
        }
        findings
    }

    /// Only the Git index tells a deleted file from one that a sparse checkout leaves out.
    fn is_deleted(&self, audit: &AllowAudit, file: &str) -> bool {
        let deleted = |index| audit.is_deleted(file, || Arc::clone(index));
        self.git_index.as_ref().is_some_and(deleted)
    }
}

/// Without added lines, only rows of deleted files matter. They cannot be judged without Git, or
/// when a sparse checkout leaves out the baseline file itself.
fn has_rows_to_judge(root: &Path, file: &str, git_index: Option<&Vec<PathBuf>>) -> bool {
    let path = normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(root, file));
    git_index.is_some_and(|index| {
        path.symlink_metadata().is_ok()
            || index
                .binary_search_by(|entry| cmp_os_str_paths(entry, &path))
                .is_err()
    })
}
