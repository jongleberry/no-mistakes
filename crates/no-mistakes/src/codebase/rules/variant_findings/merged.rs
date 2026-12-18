use super::{
    identity, move_line, FxHashSet, PostgresFindings, RuleFinding, SqlFactSite,
    SqlStatementFileFacts, VariantFindingDedup,
};
use crate::codebase::check_facts::CheckFactMap;

impl VariantFindingDedup<'_> {
    pub(crate) fn with_baseline_owners(mut self, enabled: bool) -> Self {
        self.track_baseline_owners = enabled;
        self
    }

    pub(crate) fn record_baseline_owners(&self, output: &PostgresFindings, facts: &CheckFactMap) {
        let Some(sink) = &facts.baseline_sql_gaps else {
            return;
        };
        for (&index, owners) in &self.baseline_owners {
            let finding = &output.0[index].finding;
            sink.merged_finding_owners
                .entry((
                    finding.rule.clone(),
                    finding.file.clone(),
                    finding.line,
                    finding.message.clone(),
                ))
                .or_default()
                .extend(owners.iter().cloned());
        }
    }

    fn record_owner(&mut self, index: usize, facts: &SqlStatementFileFacts) {
        if self.track_baseline_owners {
            if let Some(locations) = &facts.variant_locations {
                self.baseline_owners
                    .entry(index)
                    .or_default()
                    .insert((facts.path.clone(), locations.call_index));
            }
        }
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
        if facts
            .variant_locations
            .as_ref()
            .is_some_and(|l| l.identifier_member.is_some())
        {
            return self.push(output, facts, site, source, finding);
        }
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
            let foreign = self
                .track_baseline_owners
                .then(|| {
                    let position = facts.variant_locations.as_ref()?.position(site.clone())?;
                    self.foreign_file(facts, position)
                })
                .flatten();
            let index = output.len();
            self.push(output, facts, site, source, finding);
            if foreign.as_ref().is_some_and(|file| {
                output
                    .0
                    .get(index)
                    .is_some_and(|finding| finding.finding.file == *file)
            }) {
                self.record_owner(index, facts);
            }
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
        let imported = foreign.is_some();
        let located = (!imported).then_some(offset);
        let retarget = foreign.filter(|file| *file != finding.file);
        move_line(&mut finding, retarget, line);
        let identity = identity(&finding, offset);
        if let Some((index, messages)) = self.merged.get_mut(&identity) {
            let index = *index;
            let original = output.get_mut(index);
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
            if imported {
                self.record_owner(index, facts);
            }
            return;
        }
        if self.keep_at(&finding, Some(offset)) {
            let messages = FxHashSet::from_iter([finding.message.clone()]);
            let index = output.len();
            self.merged.insert(identity, (index, messages));
            if imported {
                self.record_owner(index, facts);
            }
            output.push_at(finding, located);
        }
    }
}
