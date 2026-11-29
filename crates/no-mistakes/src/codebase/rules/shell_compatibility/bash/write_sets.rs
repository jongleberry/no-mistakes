use super::{
    super::lex::{Boundary, Word},
    case_unset::CaseUnsetCtx,
    command::remember_command,
    state::State,
};
use crate::fx::{FxHashMap, FxHashSet};
use case_stack::{is_function_header, WriteCaseStack};
use scope::{extend_scope_writes, finish_scope, record_global_writes, track_loop, Scope, Writes};

mod case_stack;
mod query;
mod scope;
pub(super) struct Command<'a> {
    pub words: Vec<Word<'a>>,
    pub scope: usize,
    pub boundary: Boundary<'a>,
}

#[derive(Default)]
pub(super) struct WriteSets {
    touches_by_scope: FxHashMap<usize, FxHashSet<String>>,
    empties_by_scope: FxHashMap<usize, FxHashSet<String>>,
    ci_empties_by_scope: FxHashMap<usize, FxHashSet<String>>,
    locals_by_scope: FxHashMap<usize, FxHashSet<String>>,
    dynamic_unset_scopes: FxHashSet<usize>,
    all_functions: FxHashSet<String>,
    forward_called: FxHashSet<String>,
    calls: FxHashMap<usize, (usize, String, bool)>,
    last_call_by_fn: FxHashMap<usize, usize>,
    empty_positions: FxHashMap<String, Vec<usize>>,
    ci_empty_positions: FxHashMap<String, Vec<usize>>,
    dynamic_unset_positions: Vec<usize>,
    dynamic_scalar_positions: Vec<usize>,
    dynamic_touches: FxHashSet<String>,
    touches: FxHashMap<String, Vec<usize>>,
    range_touches: FxHashMap<String, Vec<usize>>,
    range_empties: FxHashMap<String, Vec<usize>>,
    empty: FxHashSet<String>,
}

impl WriteSets {
    pub fn new(commands: &[Command<'_>]) -> Self {
        let mut summary = Self::default();
        for command in commands {
            if let Boundary::Open {
                function: Some((name, true)),
                ..
            } = command.boundary
            {
                summary.all_functions.insert(name.to_owned());
            }
        }
        let mut stack = Vec::new();
        let mut functions = FxHashMap::default();
        let mut cases = WriteCaseStack::default();
        let mut incoming = Boundary::End;
        for (index, command) in commands.iter().enumerate() {
            if summary.handle_scope_boundary(index, command, &mut stack, &mut functions, &mut cases)
            {
                incoming = Boundary::End;
                continue;
            }
            cases.track_command(&command.words);
            let loop_var = track_loop(index, &command.words, &mut stack, &mut summary);
            let dynamic =
                command.scope > 0 || stack.iter().any(|w| matches!(w.scope, Scope::Repeat));
            let pos = if dynamic { usize::MAX } else { index };
            let called = (!is_function_header(commands, index))
                .then(|| summary.resolve_call(&command.words, &functions))
                .flatten();
            let callback_known = called.as_ref().is_some_and(|(_, _, is_cb)| *is_cb);
            if let Some((fn_idx, name, is_cb)) = called {
                summary.calls.insert(index, (fn_idx, name, is_cb));
                summary
                    .last_call_by_fn
                    .entry(fn_idx)
                    .and_modify(|existing| *existing = (*existing).max(pos))
                    .or_insert(pos);
            }
            let mut state = State::collect_writes();
            state.derived_from = std::mem::take(&mut cases.derived);
            state.nocasematch = cases.nocasematch;
            remember_command(
                &command.words,
                command.scope > 0,
                callback_known,
                &mut state,
                &mut cases,
            );
            if let Some(var) = loop_var {
                state.touch(var);
                cases.invalidate(var);
            }
            cases.derived = std::mem::take(&mut state.derived_from);
            cases.nocasematch = state.nocasematch;
            let mut cmd = state.into_writes();
            for name in summary.call_touches(index) {
                cases.invalidate(name);
            }
            cmd.touches
                .extend(summary.call_touches(index).iter().cloned());
            cmd.empties
                .extend(summary.call_empties(index).iter().cloned());
            cmd.ci_empties
                .extend(summary.call_ci_empties(index).iter().cloned());
            cmd.dynamic_unset |= summary.call_dynamic_unset(index);
            let uncond_local = incoming == Boundary::End
                && command.boundary != Boundary::Other
                && !command.words.iter().any(|w| w.redirect);
            if let Some(scope) = stack.last_mut() {
                scope.locals.extend(cmd.locals.iter().cloned());
                if uncond_local
                    && scope.cond_depth == 0
                    && matches!(
                        scope.scope,
                        Scope::Group {
                            function: Some(_),
                            ..
                        }
                    )
                {
                    scope.must_locals.extend(cmd.locals.iter().cloned());
                }
            }
            record_global_writes(&mut summary, &stack, &cmd, (index, pos, dynamic));
            extend_scope_writes(&mut stack, cmd);
            incoming = command.boundary;
        }
        summary
    }

    fn handle_scope_boundary<'a>(
        &mut self,
        index: usize,
        command: &Command<'a>,
        stack: &mut Vec<Writes<'a>>,
        functions: &mut FxHashMap<&'a str, usize>,
        cases: &mut WriteCaseStack,
    ) -> bool {
        match command.boundary {
            Boundary::CasePattern => {
                let mut state = State::collect_writes();
                super::condition::vars::collect_arithmetic_writes(&command.words, |name| {
                    state.touch(name);
                    cases.invalidate_pattern_var(name);
                });
                let cmd = state.into_writes();
                let dynamic =
                    command.scope > 0 || stack.iter().any(|w| matches!(w.scope, Scope::Repeat));
                let pos = if dynamic { usize::MAX } else { index };
                record_global_writes(self, stack, &cmd, (index, pos, dynamic));
                extend_scope_writes(stack, cmd);
                cases.pattern(&command.words);
                true
            }
            Boundary::CaseArm(kind) if command.words.is_empty() => {
                cases.arm_end(kind);
                true
            }
            Boundary::Unanalyzable(_) => true,
            Boundary::Open {
                isolated,
                function,
                enters_function,
                ..
            } => {
                if isolated {
                    cases.open_isolated(enters_function);
                }
                stack.push(Writes::new(index, Scope::Group { isolated, function }));
                true
            }
            Boundary::Close { .. } => {
                if let Some(writes) = stack.pop() {
                    if matches!(writes.scope, Scope::Group { isolated: true, .. }) {
                        cases.close_isolated();
                    }
                    if let Scope::Group {
                        function: Some((name, brace_body)),
                        ..
                    } = writes.scope
                    {
                        if brace_body {
                            functions.insert(name, writes.index);
                            if self.forward_called.contains(name) {
                                self.last_call_by_fn.insert(writes.index, usize::MAX);
                            }
                        } else {
                            functions.remove(name);
                        }
                    }
                    finish_scope(self, writes, stack.last_mut());
                }
                true
            }
            _ => false,
        }
    }
}
