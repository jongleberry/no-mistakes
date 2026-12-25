//! `try`/`catch`/`finally` exit propagation for `given` texts of leaving arms.

use super::super::super::ScopeVisitor;
use super::super::GivenExits;
use super::GivenTexts;
use crate::embedded::helpers::GivenStep;

pub(in crate::embedded::walk) type TryLeaving = Vec<(GivenTexts, GivenExits)>;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn take_try_leaving_given(&mut self) -> TryLeaving {
        self.try_leaving_given.pop().unwrap_or_default()
    }
    pub(in crate::embedded::walk::variants) fn arm_exits(
        &self,
        before: &GivenTexts,
        after: &GivenTexts,
        exits: Option<GivenExits>,
        throws_after: impl FnOnce(u32) -> bool,
    ) -> Option<GivenExits> {
        let mut exits = exits?;
        if !exits.throw && !self.try_leaving_given.is_empty() {
            if let Some(end) = self.earliest_new_given_end(before, after) {
                exits.throw = throws_after(end);
            }
        }
        Some(exits)
    }
    fn earliest_new_given_end(&self, before: &GivenTexts, after: &GivenTexts) -> Option<u32> {
        let sites = self.imported_sites.borrow();
        after
            .iter()
            .filter_map(|(index, name, after_text)| {
                let (after_root, after_steps) = sites.split(after_text);
                let shared = match find_entry(before, *index, name) {
                    Some((_, _, before_text)) => {
                        let (before_root, before_steps) = sites.split(before_text);
                        if before_root != after_root {
                            return None;
                        }
                        before_steps.iter().zip(&after_steps).take_while(|(a, b)| a == b).count()
                    }
                    None => 0,
                };
                after_steps[shared..].iter().filter_map(step_end).min()
            })
            .min()
    }

    pub(in crate::embedded::walk) fn propagate_try_leaving(
        &mut self,
        leaving: &[(GivenTexts, GivenExits)],
        caught: bool,
    ) {
        let Some(outer) = self.try_leaving_given.last_mut() else {
            return;
        };
        for (texts, exits) in leaving {
            let exits = if caught { exits.past_catch() } else { *exits };
            if exits.any() && !texts.is_empty() {
                outer.push((texts.clone(), exits));
            }
        }
    }

    pub(in crate::embedded::walk) fn push_outer_try_leaving(
        &mut self,
        texts: &GivenTexts,
        exits: GivenExits,
    ) {
        if exits.any() && !texts.is_empty() {
            if let Some(outer) = self.try_leaving_given.last_mut() {
                outer.push((texts.clone(), exits));
            }
        }
    }

    pub(in crate::embedded::walk) fn join_try_leaving_where(
        &mut self,
        leaving: &[(GivenTexts, GivenExits)],
        keep: impl Fn(GivenExits) -> bool,
    ) {
        for (arm, exits) in leaving {
            if keep(*exits) {
                let current = self.given_texts();
                self.join_given(&current, arm, (None, None));
            }
        }
    }

    pub(in crate::embedded::walk) fn apply_phase_delta(
        &mut self,
        base: &GivenTexts,
        phase_in: &GivenTexts,
        phase_out: &GivenTexts,
    ) -> GivenTexts {
        let mut updated = Vec::new();
        for (index, name, base_text) in base {
            let Some((_, _, out_text)) = find_entry(phase_out, *index, name) else {
                continue;
            };
            let text = match find_entry(phase_in, *index, name) {
                Some((_, _, in_text)) => self
                    .combine_delta(base_text, in_text, out_text, false)
                    .unwrap_or_else(|| out_text.clone()),
                None => out_text.clone(),
            };
            updated.push((*index, name.clone(), text));
        }
        updated
    }

    pub(in crate::embedded::walk) fn after_exiting_catch(
        &mut self,
        normal: &GivenTexts,
        throwing: &GivenTexts,
        catch_in: &GivenTexts,
        catch_out: &GivenTexts,
        exits: GivenExits,
    ) -> GivenTexts {
        if exits.reaches_after_try() {
            return self.apply_phase_delta(throwing, catch_in, catch_out);
        }
        let mut updated = Vec::new();
        for (index, name, normal_text) in normal {
            let text = match (
                find_entry(catch_in, *index, name),
                find_entry(catch_out, *index, name),
            ) {
                (Some((_, _, in_text)), Some((_, _, out_text))) => self
                    .combine_delta(normal_text, in_text, out_text, true)
                    .unwrap_or_else(|| normal_text.clone()),
                _ => normal_text.clone(),
            };
            updated.push((*index, name.clone(), text));
        }
        updated
    }

    pub(in crate::embedded::walk) fn restore_after_finally(
        &mut self,
        after: &GivenTexts,
        finally_in: &GivenTexts,
        finally_out: &GivenTexts,
    ) {
        let next = self.apply_phase_delta(after, finally_in, finally_out);
        self.restore_given(&next);
    }

    fn combine_delta(
        &mut self,
        base_text: &str,
        in_text: &str,
        out_text: &str,
        only_repeating: bool,
    ) -> Option<String> {
        let (base_split, in_split, out_split) = {
            let sites = self.imported_sites.borrow();
            (
                sites.split(base_text),
                sites.split(in_text),
                sites.split(out_text),
            )
        };
        if out_split.0 != base_split.0
            || in_split.0 != base_split.0
            || !out_split.1.starts_with(&in_split.1)
        {
            return None;
        }
        let delta = &out_split.1[in_split.1.len()..];
        if only_repeating && !delta.iter().any(GivenStep::repeats) {
            return None;
        }
        let mut steps = base_split.1;
        steps.extend_from_slice(delta);
        Some(self.imported_sites.borrow_mut().after(&base_split.0, steps))
    }
}

fn step_end(step: &GivenStep) -> Option<u32> {
    match step {
        GivenStep::Call(call) => Some(call.span.1),
        GivenStep::Escaped { at, .. } => Some(*at),
        GivenStep::Either(left, right) => left.iter().chain(right).filter_map(step_end).min(),
    }
}

fn find_entry<'a>(
    texts: &'a GivenTexts,
    index: usize,
    name: &str,
) -> Option<&'a (usize, String, String)> {
    texts
        .iter()
        .find(|(known_index, known_name, _)| *known_index == index && known_name == name)
}
