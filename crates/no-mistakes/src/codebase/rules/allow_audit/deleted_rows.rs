//! Metric baseline rows whose file is gone. An incomplete inventory proves nothing, so such a run
//! reports none. Without Git the index is empty, and every file missing from disk is gone.

use super::{ConfigAnchor, MissingFiles, RuleFinding};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::baseline::BaselineEntry;
use std::path::Path;

pub(crate) struct DeletedRows<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    rule: &'a RuleDef,
    sources: &'a SourceStore,
    session: &'a AnalysisSession,
    missing: MissingFiles,
}

impl<'a> DeletedRows<'a> {
    pub(crate) fn new(
        root: &'a Path,
        config: &'a NoMistakesConfig,
        rule: &'a RuleDef,
        sources: &'a SourceStore,
        session: Option<&'a AnalysisSession>,
    ) -> Option<Self> {
        Some(Self {
            root,
            config,
            rule,
            sources,
            session: session?,
            missing: MissingFiles::complete(root, config, rule, sources)?,
        })
    }

    /// `lists` are the row lists of the committed `baselineFile`; `inline` is the rule's `exceptions`.
    pub(crate) fn findings(
        &self,
        baseline_file: Option<&str>,
        lists: &[(&str, &[BaselineEntry])],
        inline: &[BaselineEntry],
    ) -> Vec<RuleFinding> {
        let anchor = ConfigAnchor::resolve(self.root, self.config, Some(self.sources), self.rule);
        let line = |index| anchor.option_item_line("exceptions", index);
        let mut findings = self.deleted(&anchor, inline, line);
        if let Some(file) = baseline_file {
            let anchor = ConfigAnchor::baseline(self.root, file, self.sources);
            for (list, rows) in lists {
                findings.extend(self.deleted(&anchor, rows, |index| anchor.row_line(list, index)));
            }
        }
        findings
    }

    fn deleted(
        &self,
        anchor: &ConfigAnchor,
        rows: &[BaselineEntry],
        line: impl Fn(usize) -> usize,
    ) -> Vec<RuleFinding> {
        let git_index = || {
            self.session
                .visible_paths(self.root)
                .git_index_paths_for(self.root)
        };
        let deleted = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.missing.is_deleted(&row.file, git_index));
        deleted
            .map(|(index, row)| {
                // A whole-file ceiling has no symbol of its own to name.
                let subject = match row.symbol.as_str() {
                    "<file>" => format!("file `{}`", row.file),
                    symbol => format!("`{symbol}` in `{}`", row.file),
                };
                let detail = format!(
                    "stale baseline entry for {subject}: the file no longer exists; remove the entry from `{}`",
                    anchor.file()
                );
                let message = match &self.rule.message {
                    Some(custom) => format!("{custom}: {detail}"),
                    None => detail,
                };
                let target = Some("stale-baseline".to_string());
                anchor.emit(&self.rule.rule, line(index), message, None, target)
            })
            .collect()
    }
}
