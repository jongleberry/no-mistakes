use super::{
    super::{
        super::lex::Boundary,
        case_unset::CaseUnsetCtx,
        condition,
        frames::{has_dead_arm, Frame},
        guard::Leave,
        state::{ArrayState, State},
        write_sets::{Command, WriteSets},
    },
    Flow,
};

impl<'a> Flow<'a> {
    pub(super) fn compute_leave(
        &self,
        words: &[&super::super::super::lex::Word<'a>],
        scope: usize,
        outgoing: Boundary<'a>,
        redirected: bool,
    ) -> Leave {
        if !redirected && matches!(outgoing, Boundary::End | Boundary::CaseArm(_)) {
            super::super::guard::leaves(
                words,
                scope,
                &self.frames,
                &self.fn_exits,
                &self.live_functions,
            )
        } else {
            Leave::None
        }
    }

    pub(super) fn report_nested_function_definition(&mut self, line: usize, called: &str) {
        if has_dead_arm(&self.frames) {
            return;
        }
        self.unanalyzable.push((
            line,
            format!("call to `{called}` may define nested functions at runtime; move the nested definitions to the enclosing shell scope to analyze their effects"),
        ));
    }

    pub(super) fn observe_statement(&mut self, leave: Leave) {
        match self.frames.last_mut() {
            Some(Frame::If(branch)) => branch.command(leave),
            Some(Frame::Case(case)) => case.command(leave),
            Some(Frame::Repeat(repeat)) => repeat.command(leave),
            Some(Frame::Group(group)) => group.leave = group.leave.combine(leave),
            None => {}
        }
    }

    fn record_function_return(&mut self) {
        for frame in self.frames.iter_mut().rev() {
            if let Frame::Group(group) = frame {
                if group.function.is_some() {
                    group.record_return(&self.state);
                    return;
                }
                if group.isolated {
                    return;
                }
            }
        }
    }

    pub(super) fn run_command(
        &mut self,
        (index, command): (usize, &Command<'a>),
        outgoing: Boundary<'a>,
        redirected: bool,
        (leave, returning): (Leave, bool),
        write_sets: &WriteSets,
        mut analyze: impl FnMut(&mut State, &mut Vec<Frame<'a>>),
    ) {
        let incoming = self.incoming;
        let called = write_sets.called_function(index);
        let is_callback = write_sets.call_is_callback(index);
        let conditional = matches!(incoming, Boundary::And | Boundary::Or | Boundary::Other)
            || outgoing == Boundary::Other
            || redirected
            || is_callback
            || called.is_some_and(|name| self.fn_redirected.contains(name));
        let active_cond = (incoming == Boundary::And)
            .then(|| self.pending_cond.take())
            .flatten();
        let before = conditional.then(|| self.state.clone());
        if let Some(cond) = &active_cond {
            self.state.promote_condition(cond);
        }
        if matches!(incoming, Boundary::And | Boundary::Or) {
            if let Some(guard) = self.pending {
                self.state.set_known(guard.name, ArrayState::Empty);
            }
            self.state.mark_guarded_maybe();
        }
        analyze(&mut self.state, &mut self.frames);
        if returning && !has_dead_arm(&self.frames) {
            self.record_function_return();
        }
        let call_touches = write_sets.call_touches(index);
        for name in call_touches {
            self.frames.invalidate(name);
        }
        self.state
            .invalidate(write_sets.call_empties(index), call_touches);
        self.state.invalidate_ci(write_sets.call_ci_empties(index));
        if write_sets.call_dynamic_scalar(index) {
            self.state
                .apply_arithmetic_write(None, |name| self.frames.invalidate_arithmetic(name));
        }
        if write_sets.call_dynamic_unset(index) {
            self.state.record_dynamic_unset();
        }
        if let Some(called) = called {
            if let Some(word) = command
                .words
                .first()
                .filter(|_| write_sets.call_may_define_nested_function(index))
            {
                self.report_nested_function_definition(word.line, called);
            }
            self.apply_function_call(called, conditional, write_sets);
        }
        if let Some(mut before) = before {
            if redirected {
                let mut write = |name: Option<&str>| before.apply_arithmetic_write(name, |_| {});
                for word in command.words.iter().filter(|word| word.redirect) {
                    condition::collect_word_writes(word, &mut write);
                    write_sets
                        .arithmetic_dependencies
                        .inline_written_by(word, &mut write);
                }
            }
            let gained = active_cond.filter(|cond| {
                outgoing == Boundary::End
                    && !redirected
                    && !is_callback
                    && !called.is_some_and(|name| self.fn_redirected.contains(name))
                    && !leave.is_leaving()
                    && !cond
                        .vars()
                        .any(|var| write_sets.touched_in_range(var, index, index))
            });
            let gained_names = gained
                .as_ref()
                .map_or_else(Vec::new, |cond| self.state.nonempty_under(cond));
            before.merge(&self.state);
            if let Some(cond) = gained {
                for name in gained_names {
                    before.record_condition(&name, cond.clone());
                }
            }
            self.state = before;
        }
    }
}
