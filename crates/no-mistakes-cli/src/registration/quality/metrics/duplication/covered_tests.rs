use no_mistakes_metrics::duplication::{CloneSpan, SourceToken};
use no_mistakes_rules_testing::test_no_duplicate_bodies::{ReportedTest, TestSpan};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct CoveredTestIndex<'a> {
    by_file: FxHashMap<&'a str, Vec<(TestSpan, usize)>>,
    group_sets: FxHashSet<Vec<usize>>,
}

impl<'a> CoveredTestIndex<'a> {
    pub(super) fn new(groups: &'a [Vec<ReportedTest>]) -> Option<Self> {
        if groups.is_empty() {
            return None;
        }
        let mut ids: FxHashMap<(&'a str, TestSpan), usize> = FxHashMap::default();
        let mut by_file: FxHashMap<&'a str, Vec<(TestSpan, usize)>> = FxHashMap::default();
        let mut group_sets = FxHashSet::default();
        for group in groups {
            let mut members = Vec::with_capacity(group.len());
            for test in group {
                let key = (test.file.as_ref(), test.span);
                let next_id = ids.len();
                let id = *ids.entry(key).or_insert_with(|| {
                    by_file.entry(key.0).or_default().push((key.1, next_id));
                    next_id
                });
                members.push(id);
            }
            members.sort_unstable();
            members.dedup();
            if members.len() > 1 {
                group_sets.insert(members);
            }
        }
        if group_sets.is_empty() {
            return None;
        }
        for spans in by_file.values_mut() {
            spans.sort_by_key(|(span, _)| span.outer_end.saturating_sub(span.outer_start));
        }
        Some(Self {
            by_file,
            group_sets,
        })
    }

    pub(super) fn covers(
        &self,
        spans: &[CloneSpan],
        tokens_by_file: &FxHashMap<&str, &[SourceToken]>,
    ) -> bool {
        if spans.len() < 2 {
            return false;
        }
        let mut candidates_per_span = Vec::with_capacity(spans.len());
        for span in spans {
            let (Some(tests), Some(tokens)) = (
                self.by_file.get(span.file.as_str()),
                tokens_by_file.get(span.file.as_str()),
            ) else {
                return false;
            };
            let matched: Vec<usize> = tests
                .iter()
                .filter_map(|&(test, id)| span_matches_whole_test(span, test, tokens).then_some(id))
                .collect();
            if matched.is_empty() {
                return false;
            }
            candidates_per_span.push(matched);
        }
        if candidates_per_span.iter().all(|ids| ids.len() == 1) {
            let mut ids: Vec<usize> = candidates_per_span.into_iter().map(|ids| ids[0]).collect();
            ids.sort_unstable();
            ids.dedup();
            return ids.len() == spans.len() && self.group_sets.contains(&ids);
        }
        let mut chosen = Vec::with_capacity(spans.len());
        let mut budget = 256usize;
        self.matches_group(&candidates_per_span, 0, &mut chosen, &mut budget)
    }

    fn matches_group(
        &self,
        candidates: &[Vec<usize>],
        index: usize,
        chosen: &mut Vec<usize>,
        budget: &mut usize,
    ) -> bool {
        if *budget == 0 {
            return false;
        }
        if index == candidates.len() {
            *budget -= 1;
            let mut sorted = chosen.clone();
            sorted.sort_unstable();
            sorted.dedup();
            return sorted.len() == candidates.len() && self.group_sets.contains(&sorted);
        }
        for &id in &candidates[index] {
            if chosen.contains(&id) {
                continue;
            }
            chosen.push(id);
            if self.matches_group(candidates, index + 1, chosen, budget) {
                return true;
            }
            chosen.pop();
        }
        false
    }
}

fn span_matches_whole_test(clone: &CloneSpan, test: TestSpan, file_tokens: &[SourceToken]) -> bool {
    if clone.start_offset > test.body_start || clone.end_offset < test.body_end {
        return false;
    }
    if clone.start_offset >= test.outer_start && clone.end_offset <= test.outer_end {
        return true;
    }
    let start = file_tokens.partition_point(|token| token.offsets().0 < clone.start_offset);
    let end = file_tokens.partition_point(|token| token.offsets().1 <= clone.end_offset);
    file_tokens[start..end].iter().all(|token| {
        let (tok_start, tok_end) = token.offsets();
        (tok_start >= test.outer_start && tok_end <= test.outer_end) || !token.is_substantive()
    })
}
