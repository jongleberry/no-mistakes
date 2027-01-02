use super::{
    super::lex::{Boundary, Word},
    case_unset::CaseUnsetCtx,
    command::remember_command,
    state::State,
};
use boundaries::extend_scope_writes;
use case_stack::{invalidate_static, is_function_header, WriteCaseStack};
use functions::FunctionIndex;
use rustc_hash::{FxHashMap, FxHashSet};
use scope::{record_global_writes, track_loop, Scope};

mod boundaries;
mod case_stack;
mod command_facts;
mod functions;
mod query;
mod scope;
pub(super) struct Command<'a> {
    pub words: Vec<Word<'a>>,
    pub scope: usize,
    pub boundary: Boundary<'a>,
}

#[derive(Default)]
pub(super) struct WriteSets {
    pub arithmetic_dependencies: super::condition::ArithmeticValues,
    redirection_writes: FxHashMap<usize, (FxHashSet<String>, bool)>,
    redirections_by_open: FxHashMap<usize, usize>,
    touches_by_scope: FxHashMap<usize, FxHashSet<String>>,
    empties_by_scope: FxHashMap<usize, FxHashSet<String>>,
    ci_empties_by_scope: FxHashMap<usize, FxHashSet<String>>,
    locals_by_scope: FxHashMap<usize, FxHashSet<String>>,
    dynamic_scalar_scopes: FxHashSet<usize>,
    dynamic_unset_scopes: FxHashSet<usize>,
    all_functions: FxHashSet<String>,
    scoped_functions: command_facts::ScopedFunctions,
    functions_with_nested_definitions: FxHashSet<usize>,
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
        let (all_functions, scoped_functions, arithmetic_dependencies) =
            command_facts::collect(commands);
        let mut summary = Self {
            all_functions,
            scoped_functions,
            arithmetic_dependencies,
            ..Self::default()
        };
        let mut stack = Vec::new();
        let mut functions = FunctionIndex::default();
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
            let prev_static = std::mem::take(&mut cases.static_elements);
            state.static_elements = prev_static.clone();
            state.nocasematch = cases.nocasematch;
            remember_command(
                &command.words,
                command.scope > 0,
                callback_known,
                &summary.arithmetic_dependencies,
                &mut state,
                &mut cases,
            );
            if let Some(var) = loop_var {
                state.touch(var);
                cases.invalidate(var);
            }
            cases.derived = std::mem::take(&mut state.derived_from);
            cases.nocasematch = state.nocasematch;
            let next_static = std::mem::take(&mut state.static_elements);
            let mut cmd = state.into_writes();
            let uncond_top = incoming == Boundary::End
                && command.boundary != Boundary::Other
                && !command.words.iter().any(|w| w.redirect)
                && !stack
                    .iter()
                    .any(|w| matches!(w.scope, Scope::Repeat) || w.cond_depth > 0);
            if uncond_top {
                cases.static_elements = next_static;
            } else {
                cases.static_elements = prev_static;
                invalidate_static(
                    &mut cases.static_elements,
                    &cmd.touches,
                    &cmd.empties,
                    &cmd.ci_empties,
                    cmd.dynamic_unset || cmd.dynamic_scalar,
                );
            }
            for name in summary.call_touches(index) {
                cases.invalidate(name);
            }
            cmd.touches
                .extend(summary.call_touches(index).iter().cloned());
            cmd.empties
                .extend(summary.call_empties(index).iter().cloned());
            cmd.ci_empties
                .extend(summary.call_ci_empties(index).iter().cloned());
            if summary.call_dynamic_scalar(index) {
                cmd.dynamic_scalar = true;
                cases.derived.clear();
                cases.invalidate_arithmetic(None);
            }
            cmd.dynamic_unset |= summary.call_dynamic_unset(index);
            invalidate_static(
                &mut cases.static_elements,
                summary.call_touches(index),
                summary.call_empties(index),
                summary.call_ci_empties(index),
                summary.call_dynamic_unset(index) || summary.call_dynamic_scalar(index),
            );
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

    pub fn apply_redirection_writes(&self, close: usize, state: &mut State) {
        if let Some((names, dynamic)) = self.redirection_writes.get(&close) {
            if *dynamic {
                state.apply_arithmetic_write(None, |_| {});
            }
            for name in names {
                state.mark_arith_write(name);
            }
        }
    }

    pub fn group_redirections(&self, open: usize) -> Option<usize> {
        self.redirections_by_open.get(&open).copied()
    }
}

#[cfg(test)]
mod tests;
