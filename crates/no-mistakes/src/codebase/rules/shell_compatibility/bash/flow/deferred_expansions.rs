use super::super::super::{
    lex::{assignment, command_words, Word},
    read_targets::targets,
};
use super::{
    super::{
        assign::{has_expansion, single_word},
        frames::Group,
        write_sets::WriteSets,
    },
    Flow, Frame,
};
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(in super::super::super) struct DeferredExpansions<'a> {
    pub hits: Vec<(&'a str, usize)>,
    pub unanalyzable: Vec<(usize, String)>,
    callees: FxHashMap<(&'a str, usize, Option<bool>), FxHashSet<String>>,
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
        let target = callback.or_else(|| {
            command_words(words)
                .find(|word| assignment(word.raw).is_none())
                .filter(|word| !word.dynamic && !has_expansion(word.raw))
                .and_then(|word| single_word(word.raw))
        });
        if let Some(name) = target
            .as_deref()
            .filter(|name| self.isolated_function(name).is_some())
        {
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
                .entry((name, index, self.state.nounset_effect))
                .and_modify(|known| known.retain(|array| entry_nonempty.contains(array)))
                .or_insert_with(|| entry_nonempty.clone());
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
        let mut pending = vec![(root, active, entry_nonempty)];
        let mut seen = FxHashSet::default();
        while let Some((index, active, entry_nonempty)) = pending.pop() {
            if let Some(expansions) = self.deferred_expansions.get(&index) {
                if active {
                    self.call_time_hits
                        .extend(expansions.hits.iter().filter(|(name, _)| {
                            !entry_nonempty.contains(*name)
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
                if !seen.insert((index, active)) {
                    continue;
                }
                pending.extend(expansions.callees.iter().filter_map(
                    |((name, index, effect), nonempty)| {
                        self.diagnostic_function(name)
                            .filter(|(_, current)| current == index)
                            .map(|(_, current)| (current, effect.unwrap_or(active), nonempty))
                    },
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests;
