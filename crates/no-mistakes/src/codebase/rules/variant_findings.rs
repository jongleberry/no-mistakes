mod attribution;
use attribution::move_line;

use super::{PostgresFindings, RuleFinding};
use crate::codebase::postgres::{statements::SqlFactSite, SqlStatementFileFacts};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

type Identity = (String, usize, String, Option<String>);

#[derive(Default)]
pub(crate) struct VariantFindingDedup<'a> {
    seen: FxHashSet<Identity>,
    merged: FxHashMap<Identity, (usize, FxHashSet<String>)>,
    /// Lets a finding on SQL recovered from another module name that module.
    root: Option<PathBuf>,
    /// Reads the executor's file to honor directives written at the call site.
    sources: Option<&'a SourceStore>,
}

impl<'a> VariantFindingDedup<'a> {
    pub(crate) fn for_root(root: &Path, sources: &'a SourceStore) -> Self {
        Self {
            root: Some(root.to_path_buf()),
            sources: Some(sources),
            ..Self::default()
        }
    }

    pub(crate) fn push(
        &mut self,
        output: &mut PostgresFindings,
        facts: &SqlStatementFileFacts,
        site: SqlFactSite,
        source: Option<&str>,
        finding: RuleFinding,
    ) {
        self.push_and_record(output, facts, site, source, finding, |_| {});
    }

    pub(crate) fn push_and_record(
        &mut self,
        output: &mut PostgresFindings,
        facts: &SqlStatementFileFacts,
        site: SqlFactSite,
        source: Option<&str>,
        mut finding: RuleFinding,
        record: impl FnOnce(&RuleFinding),
    ) {
        if let Some(locations) = &facts.variant_locations {
            if let Some(position) = locations.position(site) {
                if self.foreign_file(facts, position).is_some() {
                    if let Some((file, line)) =
                        self.caller_suppression(facts, locations, &finding.rule)
                    {
                        move_line(&mut finding, Some(file), line);
                        record(&finding);
                        output.push_at(finding, None);
                        return;
                    }
                }
                // A rule that has not named the module itself still carries the
                // executor's file, and `source` is then that file's text too.
                let retarget = self
                    .foreign_file(facts, position)
                    .filter(|file| *file != finding.file);
                let disabled_call = retarget.is_none()
                    && source.is_some_and(|source| {
                        let line = position
                            .source_path
                            .as_ref()
                            .map_or(locations.original_call_line, |_| {
                                position.source_line as u32
                            });
                        crate::codebase::ts_source::matching_disable_directive(
                            source,
                            Some(line),
                            &finding.rule,
                        )
                        .is_some()
                    });
                let line = if disabled_call && position.source_path.is_none() {
                    locations.original_call_line as usize
                } else {
                    position.source_line
                };
                move_line(&mut finding, retarget, line);
                record(&finding);
                // Keep disabled executions for suppression accounting, without
                // hiding another execution of the same SQL token.
                if !disabled_call && !self.keep_at(&finding, position.source_offset) {
                    return;
                }
                output.push_at(finding, position.source_offset);
                return;
            }
        }
        record(&finding);
        output.push(finding);
    }

    /// Preserve every semantic requirement while retaining one physical finding.
    /// This is used by consumers whose output buffer stays stable during scanning.
    pub(crate) fn push_merged(
        &mut self,
        output: &mut PostgresFindings,
        facts: &SqlStatementFileFacts,
        site: SqlFactSite,
        source: Option<&str>,
        mut finding: RuleFinding,
    ) {
        let position = facts.variant_locations.as_ref().and_then(|locations| {
            locations.position(site.clone()).and_then(|position| {
                let disabled = source.is_some_and(|source| {
                    crate::codebase::ts_source::matching_disable_directive(
                        source,
                        Some(locations.original_call_line),
                        &finding.rule,
                    )
                    .is_some()
                });
                position.source_offset.filter(|_| !disabled).map(|offset| {
                    (
                        offset,
                        position.source_line,
                        self.foreign_file(facts, position),
                    )
                })
            })
        });
        let Some((offset, line, foreign)) = position else {
            self.push(output, facts, site, source, finding);
            return;
        };
        if foreign.is_some() {
            if let Some((file, line)) = facts
                .variant_locations
                .as_ref()
                .and_then(|loc| self.caller_suppression(facts, loc, &finding.rule))
            {
                move_line(&mut finding, Some(file), line);
                output.push_at(finding, None);
                return;
            }
        }
        // A byte offset into another module cannot tell two executions of the
        // same helper token apart from a plain finding there, so keep none.
        let located = foreign.is_none().then_some(offset);
        let retarget = foreign.filter(|file| *file != finding.file);
        move_line(&mut finding, retarget, line);
        let identity = identity(&finding, offset);
        if let Some((index, messages)) = self.merged.get_mut(&identity) {
            let original = output.get_mut(*index);
            if messages.insert(finding.message.clone()) {
                let prefix = format!("{}:{}: ", finding.file, finding.line);
                let message = finding
                    .message
                    .strip_prefix(&prefix)
                    .unwrap_or(&finding.message);
                original.message.push_str("; ");
                original.message.push_str(message);
            }
            if original.import != finding.import {
                original.import = None;
            }
            return;
        }
        if self.keep_at(&finding, Some(offset)) {
            let messages = FxHashSet::from_iter([finding.message.clone()]);
            self.merged.insert(identity, (output.len(), messages));
            output.push_at(finding, located);
        }
    }

    pub(crate) fn keep_at(&mut self, finding: &RuleFinding, offset: Option<usize>) -> bool {
        offset.is_none_or(|offset| self.seen.insert(identity(finding, offset)))
    }
}

fn identity(finding: &RuleFinding, offset: usize) -> Identity {
    (
        finding.file.clone(),
        offset,
        finding.rule.clone(),
        finding.target.clone(),
    )
}

pub(crate) fn index_sql_variants(
    statements: &[SqlStatementFileFacts],
) -> FxHashMap<(usize, usize), &SqlStatementFileFacts> {
    statements
        .iter()
        .filter_map(|s| {
            let loc = s.variant_locations.as_ref()?;
            Some(((loc.call_index, loc.variant_index), s))
        })
        .collect()
}
