use super::super::super::{
    lex::{assignment, command_words, Word},
    read_targets::targets,
};
use super::{
    super::{frames::Group, write_sets::WriteSets},
    Flow, Frame,
};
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
    fn isolated_function(&self, name: &str) -> Option<(&'a str, usize)> {
        let (&name, &index) = self.isolated_deferred.get_key_value(name)?;
        (self.live_functions.get(name) == Some(&index)).then_some((name, index))
    }

    fn diagnostic_function(&self, name: &str) -> Option<(&'a str, usize)> {
        self.active_functions
            .get_key_value(name)
            .map(|(&name, &index)| (name, index))
            .or_else(|| self.isolated_function(name))
    }

    pub(super) fn record_isolated_call(&mut self, words: &[Word<'_>], write_sets: &WriteSets) {
        let callback = targets(words).and_then(|read| read.callback).flatten();
        let target = callback.as_deref().or_else(|| {
            command_words(words)
                .find(|word| assignment(word.raw).is_none())
                .map(|word| word.raw)
        });
        if let Some(name) = target.filter(|name| self.isolated_function(name).is_some()) {
            self.record_call_time_expansions(name, write_sets, &self.state.true_arrays());
        }
    }

    pub(super) fn record_call_time_expansions(
        &mut self,
        called: &str,
        write_sets: &WriteSets,
        entry_nonempty: &FxHashSet<String>,
    ) {
        let Some((name, index)) = self.diagnostic_function(called) else {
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
            self.emit_deferred_expansions(index, self.state.active, write_sets, entry_nonempty);
        }
    }

    pub(in super::super::super) fn truncate_unanalyzable(&mut self, len: usize) {
        self.unanalyzable.truncate(len);
        self.deferred_advisory_offsets
            .retain(|_, offset| *offset < len);
    }

    fn emit_deferred_expansions(
        &mut self,
        root: usize,
        active: bool,
        write_sets: &WriteSets,
        entry_nonempty: &FxHashSet<String>,
    ) {
        let mut pending = vec![(root, active)];
        let mut seen = FxHashSet::default();
        while let Some((index, active)) = pending.pop() {
            if !seen.insert((index, active)) {
                continue;
            }
            if let Some(expansions) = self.deferred_expansions.get(&index) {
                if active {
                    self.call_time_hits
                        .extend(expansions.hits.iter().filter(|(name, _)| {
                            index != root
                                || !entry_nonempty.contains(*name)
                                || write_sets.touches(index).contains(*name)
                                || write_sets.locals(index).contains(*name)
                        }));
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
                            self.diagnostic_function(name)
                                .filter(|(_, current)| current == index)
                                .map(|(_, current)| (current, effect.unwrap_or(active)))
                        }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
