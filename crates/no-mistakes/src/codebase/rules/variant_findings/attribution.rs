//! Where a finding on SQL recovered from another module is reported, and which
//! caller-side directives still suppress it.

use super::VariantFindingDedup;
use crate::codebase::postgres::statements::SqlFactPosition;
use crate::codebase::postgres::SqlStatementFileFacts;
use crate::codebase::rules::RuleFinding;
use std::borrow::Cow;

impl VariantFindingDedup<'_> {
    pub(crate) fn push_attributed(
        &mut self,
        output: &mut super::PostgresFindings,
        facts: &SqlStatementFileFacts,
        site: crate::codebase::postgres::statements::SqlFactSite,
        source: Option<&str>,
        finding: RuleFinding,
    ) {
        self.seen.clear();
        self.push(output, facts, site, source, finding);
    }

    /// The executor or helper call whose directive suppresses `rule`.
    pub(super) fn caller_suppression(
        &self,
        facts: &SqlStatementFileFacts,
        locations: &crate::codebase::postgres::statements::SqlVariantLocations,
        rule: &str,
    ) -> Option<(String, usize)> {
        let (root, sources) = (self.root.as_deref()?, self.sources?);
        let index = sources.suppressions_for_path(&facts.path)?;
        let line = std::iter::once(locations.original_call_line)
            .chain(locations.caller_lines.iter().copied())
            .find(|&line| index.matching(rule, Some(line), true).is_some())?;
        let file = crate::codebase::ts_source::relative_slash_path(root, &facts.path);
        Some((file, line as usize))
    }

    pub(in crate::codebase::rules) fn attributed_advice_source(
        &self,
        facts: &SqlStatementFileFacts,
        site: crate::codebase::postgres::statements::SqlFactSite,
        rule: &str,
    ) -> Option<(String, usize, std::sync::Arc<str>)> {
        let locations = facts.variant_locations.as_ref()?;
        let position = locations.position(site)?;
        let sources = self.sources?;
        let (file, line, source_path) =
            if let Some((file, line)) = self.caller_suppression(facts, locations, rule) {
                (file, line, facts.path.as_path())
            } else {
                let (file, path) = self.foreign_target(facts, position)?;
                (file, position.source_line, path)
            };
        let source = crate::codebase::rules::read_language_source(sources, source_path)?;
        Some((file, line, source))
    }

    /// The module whose physical lines `position` counts, when it is not the
    /// executor's own file. Findings are attributed to that module so its
    /// suppression directives apply.
    pub(super) fn foreign_file(
        &self,
        facts: &SqlStatementFileFacts,
        position: &crate::codebase::postgres::statements::SqlFactPosition,
    ) -> Option<String> {
        self.foreign_target(facts, position).map(|(file, _)| file)
    }

    fn foreign_target<'b>(
        &self,
        facts: &SqlStatementFileFacts,
        position: &'b crate::codebase::postgres::statements::SqlFactPosition,
    ) -> Option<(String, &'b std::path::Path)> {
        let path = position
            .source_path
            .as_deref()
            .filter(|path| *path != facts.path)?;
        let root = self.root.as_deref()?;
        Some((
            crate::codebase::ts_source::relative_slash_path(root, path),
            path,
        ))
    }
}

/// `position` as the executor file's own line when `inserted` names one.
pub(super) fn reported_at(
    position: &SqlFactPosition,
    inserted: Option<u32>,
) -> Cow<'_, SqlFactPosition> {
    inserted.map_or(Cow::Borrowed(position), |line| {
        Cow::Owned(SqlFactPosition {
            source_line: line as usize,
            source_path: None,
            ..position.clone()
        })
    })
}

pub(super) fn move_line(finding: &mut RuleFinding, file: Option<String>, line: usize) {
    let prefix = format!("{}:{}:", finding.file, finding.line);
    let file = file.unwrap_or_else(|| finding.file.clone());
    if let Some(message) = finding.message.strip_prefix(&prefix) {
        finding.message = format!("{file}:{line}:{message}");
    }
    finding.file = file;
    finding.line = line;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod invalid_utf8_tests;
