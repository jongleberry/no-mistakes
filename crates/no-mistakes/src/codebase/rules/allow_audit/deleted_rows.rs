//! Metric baseline rows whose file is gone. A run without a complete inventory proves nothing.

use super::{ConfigAnchor, MissingFiles, RuleFinding};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::baseline::BaselineEntry;
use std::path::Path;

pub(crate) struct DeletedRows<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    rule: &'a RuleDef,
    sources: &'a SourceStore,
    missing: MissingFiles,
}

impl<'a> DeletedRows<'a> {
    pub(crate) fn new(
        root: &'a Path,
        config: &'a NoMistakesConfig,
        rule: &'a RuleDef,
        sources: &'a SourceStore,
    ) -> Option<Self> {
        Some(Self {
            root,
            config,
            rule,
            sources,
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
        let deleted = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.missing.contains(&row.file));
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
