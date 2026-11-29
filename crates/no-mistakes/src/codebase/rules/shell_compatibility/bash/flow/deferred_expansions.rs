use super::{super::frames::Group, Flow, Frame};
use crate::fx::FxHashSet;

#[derive(Default)]
pub(in super::super::super) struct DeferredExpansions<'a> {
    pub hits: Vec<(&'a str, usize)>,
    pub unanalyzable: Vec<(usize, String)>,
    callees: FxHashSet<(&'a str, usize)>,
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
        if self.state.active {
            self.emit_deferred_expansions(index);
        } else if self.state.nounset_effect.is_none() {
            if let Some(group) = enclosing_function(&mut self.frames) {
                group.deferred_expansions.callees.insert((name, index));
            }
        }
    }

    fn emit_deferred_expansions(&mut self, index: usize) {
        let mut pending = vec![index];
        let mut seen = FxHashSet::default();
        while let Some(index) = pending.pop() {
            if !seen.insert(index) {
                continue;
            }
            if let Some(expansions) = self.deferred_expansions.get(&index) {
                self.call_time_hits.extend(&expansions.hits);
                self.unanalyzable
                    .extend(expansions.unanalyzable.iter().cloned());
                pending.extend(expansions.callees.iter().filter_map(|(name, index)| {
                    (self.active_functions.get(name) == Some(index)).then_some(*index)
                }));
            }
        }
    }
}
