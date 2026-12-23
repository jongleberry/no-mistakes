mod attribution;
mod merged;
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
    baseline_owners: FxHashMap<usize, FxHashSet<(PathBuf, usize)>>,
    track_baseline_owners: bool,
    /// Lets a finding on SQL recovered from another module name that module.
    root: Option<PathBuf>,
    /// Reads the executor's file to honor directives written at the call site.
    sources: Option<&'a SourceStore>,
    /// Reports imported constant text on the line that inserts it.
    at_insertion: bool,
}

impl<'a> VariantFindingDedup<'a> {
    pub(crate) fn for_root(root: &Path, sources: &'a SourceStore) -> Self {
        Self {
            root: Some(root.to_path_buf()),
            sources: Some(sources),
            ..Self::default()
        }
    }

    /// For a rule about the executed statement, which the executor file builds.
    pub(crate) fn at_insertion_site(mut self) -> Self {
        self.at_insertion = true;
        self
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
            if let Some(member) = &locations.identifier_member {
                finding.message.push_str(&format!(" ({member})"));
            }
            if let Some(position) = locations.position(site) {
                let inserted = position.inserted_line.filter(|_| self.at_insertion);
                let reported = attribution::reported_at(position, inserted);
                let position = reported.as_ref();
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
                if locations.identifier_member.is_none()
                    && !disabled_call
                    && !self.keep_once(&finding, position.source_offset, inserted.is_some())
                {
                    return;
                }
                output.push_at(finding, position.source_offset);
                return;
            }
        }
        record(&finding);
        output.push(finding);
    }

    pub(crate) fn keep_at(&mut self, finding: &RuleFinding, offset: Option<usize>) -> bool {
        self.keep_once(finding, offset, false)
    }

    fn keep_once(&mut self, finding: &RuleFinding, offset: Option<usize>, inserted: bool) -> bool {
        offset.is_none_or(|offset| {
            let mut identity = identity(finding, offset);
            // Foreign offsets repeat wherever the same text is inserted.
            if inserted {
                identity.2 = format!("{}@{}", identity.2, finding.line);
            }
            self.seen.insert(identity)
        })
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
