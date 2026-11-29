use super::{super::frames::Group, Flow, Frame};
use crate::fx::FxHashSet;

#[derive(Default)]
pub(in super::super::super) struct DeferredExpansions<'a> {
    pub hits: Vec<(&'a str, usize)>,
    pub unanalyzable: Vec<(usize, String)>,
    callees: FxHashSet<(&'a str, usize, Option<bool>)>,
}

pub(in super::super::super) fn dead_arm(frames: &[Frame<'_>]) -> bool {
    frames.iter().any(|frame| match frame {
        Frame::Case(case) => case.arm_is_dead(),
        Frame::If(branch) => branch.arm_is_dead(),
        _ => false,
    })
}

pub(in super::super::super) fn enclosing_function<'a, 'f>(
    frames: &'f mut [Frame<'a>],
) -> Option<&'f mut Group<'a>> {
    frames.iter_mut().rev().find_map(|frame| match frame {
        Frame::Group(group) if group.enters_function => Some(group.as_mut()),
        _ => None,
    })
}

impl<'a> Flow<'a> {
    pub(super) fn record_call_time_expansions(&mut self, called: &str) {
        let Some((&name, &index)) = self.active_functions.get_key_value(called) else {
            return;
        };
        if dead_arm(&self.frames) {
            return;
        }
        if let Some(group) = enclosing_function(&mut self.frames) {
            group
                .deferred_expansions
                .callees
                .insert((name, index, self.state.nounset_effect));
        } else {
            self.emit_deferred_expansions(index, self.state.active);
        }
    }

    pub(in super::super::super) fn truncate_unanalyzable(&mut self, len: usize) {
        self.unanalyzable.truncate(len);
        self.deferred_advisory_offsets
            .retain(|_, offset| *offset < len);
    }

    fn emit_deferred_expansions(&mut self, index: usize, active: bool) {
        let mut pending = vec![(index, active)];
        let mut seen = FxHashSet::default();
        while let Some((index, active)) = pending.pop() {
            if !seen.insert((index, active)) {
                continue;
            }
            if let Some(expansions) = self.deferred_expansions.get(&index) {
                if active {
                    self.call_time_hits.extend(&expansions.hits);
                    if !expansions.unanalyzable.is_empty() {
                        self.deferred_advisory_offsets
                            .entry(index)
                            .or_insert_with(|| {
                                let offset = self.unanalyzable.len();
                                self.unanalyzable
                                    .extend(expansions.unanalyzable.iter().cloned());
                                offset
                            });
                    }
                }
                pending.extend(
                    expansions
                        .callees
                        .iter()
                        .filter_map(|(name, index, effect)| {
                            (self.active_functions.get(name) == Some(index))
                                .then_some((*index, effect.unwrap_or(active)))
                        }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DeferredExpansions, Flow};

    #[test]
    fn truncation_allows_discarded_deferred_advisories_to_be_replayed() {
        let mut flow = Flow::default();
        let first = (1, "first advisory".to_owned());
        let second = (2, "second advisory".to_owned());
        for (index, warning) in [(1, &first), (2, &second)] {
            flow.deferred_expansions.insert(
                index,
                DeferredExpansions {
                    unanalyzable: vec![warning.clone()],
                    ..DeferredExpansions::default()
                },
            );
            flow.emit_deferred_expansions(index, true);
        }
        flow.truncate_unanalyzable(1);
        flow.emit_deferred_expansions(1, true);
        flow.emit_deferred_expansions(2, true);
        assert_eq!(flow.unanalyzable, [first, second]);
    }
}
