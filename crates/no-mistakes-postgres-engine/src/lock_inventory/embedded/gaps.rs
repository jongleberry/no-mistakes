use super::super::{Gap, PARSE_GAP, ROUTINE_GAP};
use super::{EmbeddedSqlCall, Positions, SqlStatementFileFacts};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct AlternativeGaps {
    counts: BTreeMap<Gap, usize>,
}

impl AlternativeGaps {
    pub(super) fn record(
        &mut self,
        call: &EmbeddedSqlCall,
        variant_index: usize,
        statement: &SqlStatementFileFacts,
        observed: &mut BTreeSet<usize>,
    ) -> bool {
        let truncated = call
            .variants
            .get(variant_index)
            .is_some_and(|variant| variant.variants_truncated);
        if truncated {
            self.counts.insert(
                (
                    call.line as usize,
                    "executor SQL alternatives are incomplete",
                ),
                1,
            );
        }
        let parse_gaps = statement.parse_failure_sites().map(|(site, line)| {
            let imported = statement
                .variant_locations
                .as_ref()
                .and_then(|locations| locations.position(site))
                .is_some_and(|position| position.source_path.is_some());
            let line = if imported { call.line as usize } else { line };
            (line, PARSE_GAP)
        });
        let parse_gaps: Vec<_> = parse_gaps.collect();
        observed.extend(parse_gaps.iter().map(|&(line, _)| line));
        let mut positions = None;
        let routine_gaps = statement
            .lock_inventory_unanalyzed
            .iter()
            .filter(|_| !truncated)
            .map(|&line| {
                let (_, line, _) = positions
                    .get_or_insert_with(|| Positions::new(call, variant_index))
                    .source(line, 1);
                (line, ROUTINE_GAP)
            });
        let mut counts = BTreeMap::new();
        for gap in parse_gaps
            .into_iter()
            .filter(|_| !truncated)
            .chain(routine_gaps)
        {
            *counts.entry(gap).or_insert(0) += 1;
        }
        // Alternative versions describe the same executor call and share its gaps.
        for (gap, count) in counts {
            let previous = self.counts.entry(gap).or_default();
            *previous = (*previous).max(count);
        }
        truncated || statement.parse_failed
    }

    pub(super) fn append_to(self, gaps: &mut Vec<Gap>) {
        for (gap, count) in self.counts {
            gaps.extend(std::iter::repeat_n(gap, count));
        }
    }
}
