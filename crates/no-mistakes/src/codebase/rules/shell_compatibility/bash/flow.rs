use super::super::lex::Boundary;
use super::{
    condition::Condition,
    frames::{Frame, PendingCall},
    guard::{loop_levels, Guard, Leave},
    state::{ArrayState, State},
    write_sets::{Command, WriteSets},
};
use crate::fx::{FxHashMap, FxHashSet};

mod boundaries;
mod default;
mod deferred_expansions;
mod fn_summary;
mod loops;
mod observe;
mod pending;
mod pending_calls;
mod prefix;
mod unset_fn;

pub(in super::super) use deferred_expansions::{dead_arm, enclosing_function, DeferredExpansions};
pub(super) use fn_summary::FnSummaries;

pub(super) struct Flow<'a> {
    pub state: State,
    pub call_time_hits: FxHashSet<(&'a str, usize)>,
    isolated_deferred: FxHashMap<&'a str, usize>,
    deferred_advisory_offsets: FxHashMap<usize, usize>,
    pub unanalyzable: Vec<(usize, String)>,
    frames: Vec<Frame<'a>>,
    incoming: Boundary<'a>,
    pending: Option<Guard<'a>>,
    pending_cond: Option<Condition>,
    seen_functions: FxHashMap<&'a str, usize>,
    live_functions: FxHashMap<&'a str, usize>,
    active_functions: FxHashMap<&'a str, usize>,
    redefined_functions: FxHashSet<&'a str>,
    deferred_expansions: FxHashMap<usize, DeferredExpansions<'a>>,
    fn_exits: FxHashSet<&'a str>,
    fn_nonempty: FxHashMap<&'a str, FxHashSet<String>>,
    fn_must_empty: FxHashMap<&'a str, FxHashSet<String>>,
    fn_loop_jumps: FxHashSet<&'a str>,
    fn_nounset: FxHashMap<&'a str, bool>,
    fn_redirected: FxHashSet<&'a str>,
    fn_unsets: FxHashMap<&'a str, FxHashMap<String, bool>>,
    fn_dynamic_unsets: FxHashSet<&'a str>,
    fn_pending_calls: FxHashMap<&'a str, Vec<PendingCall>>,
    restart: Option<(usize, usize, usize)>,
    loop_nest_frame: Option<usize>,
    loop_replays_left: u8,
}

impl<'a> Flow<'a> {
    pub fn command(
        &mut self,
        index: usize,
        command: &Command<'a>,
        write_sets: &'a WriteSets,
        hits_len: usize,
        mut analyze: impl FnMut(usize, &mut State, &mut Vec<Frame<'a>>),
    ) -> Option<(usize, usize, usize)> {
        let words = &command.words;
        let outgoing = command.boundary;
        let redirected = words.iter().any(|word| word.redirect);
        if self.handle_boundary(
            index,
            outgoing,
            words.is_empty(),
            redirected,
            write_sets,
            &mut analyze,
        ) {
            return None;
        }
        if outgoing == Boundary::CasePattern {
            self.handle_case_pattern(words, &mut |state, frames| analyze(index, state, frames));
            return None;
        }
        let words: Vec<_> = words.iter().filter(|word| !word.redirect).collect();
        let (words, compound) =
            self.prefix(index, &words, outgoing, redirected, write_sets, hits_len);
        if let Some(restart) = self.restart.take() {
            return Some(restart);
        }
        let incoming = self.incoming;
        if let Some(Frame::If(branch)) = self.frames.last_mut() {
            branch.condition_command(
                words,
                outgoing,
                redirected,
                &self.live_functions,
                &write_sets.arithmetic_dependencies,
            );
        }
        let leave = self.compute_leave(words, command.scope, outgoing, redirected);
        if !compound {
            self.observe_statement(if incoming == Boundary::End {
                leave
            } else {
                Leave::None
            });
        }
        self.record_jump(words, leave, outgoing, redirected);
        let conditional_unset = incoming != Boundary::End
            || outgoing == Boundary::Other
            || redirected
            || self.in_conditional_frame();
        self.forget_function_unset(words, conditional_unset);
        self.record_pending_call(index, &command.words, words, conditional_unset, write_sets);
        let returning = words.first().is_some_and(|word| word.raw == "return")
            && (leave == Leave::Flow
                || (redirected
                    && self.compute_leave(words, command.scope, outgoing, false) == Leave::Flow));
        let redirection_can_skip_command = redirected
            && (words.is_empty()
                || words
                    .iter()
                    .any(|word| super::assign::array_assignment(word.raw).is_none()));
        self.run_command(
            (index, command.words.first().map(|word| word.line)),
            outgoing,
            redirection_can_skip_command,
            (leave, returning),
            write_sets,
            |state, frames| analyze(index, state, frames),
        );
        if write_sets.called_function(index).is_none() {
            self.record_isolated_call(&command.words, write_sets);
        }
        self.update_pending(
            words,
            incoming,
            outgoing,
            (compound, redirected),
            leave,
            write_sets,
        );
        None
    }

    fn handle_case_pattern(
        &mut self,
        words: &[super::super::lex::Word<'a>],
        analyze: &mut impl FnMut(&mut State, &mut Vec<Frame<'a>>),
    ) {
        let eval_pattern = match self.frames.last_mut() {
            Some(Frame::Case(case)) => case.enter_pattern(&mut self.state),
            _ => true,
        };
        self.reset_list();
        if eval_pattern {
            analyze(&mut self.state, &mut self.frames);
        }
        if let Some(Frame::Case(case)) = self.frames.last_mut() {
            case.pattern(words, &mut self.state);
        }
    }

    fn record_jump(
        &mut self,
        words: &[&super::super::lex::Word<'a>],
        leave: Leave,
        outgoing: Boundary<'a>,
        redirected: bool,
    ) {
        let head = words.first().map(|w| w.raw);
        if leave == Leave::Flow && head != Some("return") {
            self.record_loop_jump(loop_levels(words), head == Some("break"));
        } else if !redirected
            && matches!(outgoing, Boundary::End | Boundary::CaseArm(_))
            && matches!(head, Some("break" | "continue"))
            && !head.is_some_and(|name| self.live_functions.contains_key(name))
        {
            let levels = loop_levels(words);
            if levels == Some(0) && head == Some("break") {
                self.record_loop_jump(None, true);
            } else if levels != Some(0) {
                self.record_loop_jump(levels, head == Some("break"));
            }
        }
    }
}
