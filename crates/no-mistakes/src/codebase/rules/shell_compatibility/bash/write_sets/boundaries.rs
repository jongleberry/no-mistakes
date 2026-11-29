use super::super::case_unset::CaseUnsetCtx;
use super::super::condition;
use super::super::state::CollectedWrites;
use super::scope::{
    finish_scope, is_local_in_enclosing_function, record_global_writes, Scope, Writes,
};
use super::{Boundary, Command, FxHashMap, State, WriteCaseStack, WriteSets};

impl WriteSets {
    pub(super) fn handle_scope_boundary<'a>(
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
                let mut write = |name: &str| {
                    state.touch(name);
                    cases.invalidate_pattern_var(name);
                };
                condition::vars::collect_pattern_writes(&command.words, &mut write);
                for word in command.words.iter().take_while(|word| word.raw != "*") {
                    self.arithmetic_dependencies
                        .inline_written_by(word, |name| {
                            state.apply_arithmetic_write(name, |name| {
                                cases.invalidate_pattern_var(name)
                            });
                        });
                }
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
                stack.push(Writes::new(
                    index,
                    Scope::Group {
                        isolated,
                        function,
                        enters_function,
                    },
                ));
                true
            }
            Boundary::Close { .. } => {
                if !command.words.is_empty() {
                    self.record_redirection_writes(index, command, stack, cases);
                }
                if let Some(writes) = stack.pop() {
                    if let Scope::Group {
                        enters_function,
                        function,
                        isolated,
                    } = writes.scope
                    {
                        if isolated {
                            cases.close_isolated();
                        }
                        if !enters_function && !command.words.is_empty() {
                            self.redirections_by_open.insert(writes.index, index);
                        }
                        if let Some((name, brace_body)) = function {
                            self.record_global_function(
                                name,
                                brace_body,
                                writes.index,
                                stack,
                                functions,
                            );
                        }
                    }
                    finish_scope(self, writes, stack.last_mut());
                }
                true
            }
            _ => false,
        }
    }

    fn record_redirection_writes(
        &mut self,
        index: usize,
        command: &Command<'_>,
        stack: &mut [Writes<'_>],
        cases: &mut WriteCaseStack,
    ) {
        let mut state = State::collect_writes();
        condition::vars::collect_arithmetic_writes(&command.words, |name| {
            state.touch(name);
            cases.invalidate(name);
        });
        self.arithmetic_dependencies
            .written_by(&command.words, |name| {
                state.apply_arithmetic_write(name, |name| cases.invalidate(name));
            });
        let cmd = state.into_writes();
        let dynamic = command.scope > 0 || stack.iter().any(|w| matches!(w.scope, Scope::Repeat));
        let pos = if dynamic { usize::MAX } else { index };
        if cmd.dynamic_scalar || !cmd.touches.is_empty() {
            self.redirection_writes
                .insert(index, (cmd.touches.clone(), cmd.dynamic_scalar));
        }
        let body_locals = stack
            .last_mut()
            .filter(|scope| {
                matches!(
                    scope.scope,
                    Scope::Group {
                        enters_function: true,
                        ..
                    }
                )
            })
            .map(|scope| std::mem::take(&mut scope.must_locals));
        record_global_writes(self, stack, &cmd, (index, pos, dynamic));
        extend_scope_writes(stack, cmd);
        if let (Some(scope), Some(locals)) = (stack.last_mut(), body_locals) {
            scope.must_locals = locals;
        }
    }

    fn record_global_function<'a>(
        &mut self,
        name: &'a str,
        brace_body: bool,
        index: usize,
        stack: &[Writes<'a>],
        functions: &mut FxHashMap<&'a str, usize>,
    ) {
        if stack
            .iter()
            .any(|frame| matches!(frame.scope, Scope::Group { isolated: true, .. }))
        {
            return;
        }
        if brace_body {
            functions.insert(name, index);
            if self.forward_called.contains(name) {
                self.last_call_by_fn.insert(index, usize::MAX);
            }
        } else {
            functions.remove(name);
        }
    }
}

pub(super) fn extend_scope_writes(stack: &mut [Writes<'_>], cmd: CollectedWrites) {
    let touches: Vec<String> = cmd
        .touches
        .into_iter()
        .filter(|name| !is_local_in_enclosing_function(stack, name))
        .collect();
    let empties: Vec<String> = cmd
        .empties
        .into_iter()
        .filter(|name| !is_local_in_enclosing_function(stack, name))
        .collect();
    if let Some(scope) = stack.last_mut() {
        scope.touches.extend(touches);
        scope.empties.extend(empties);
        scope.ci_empties.extend(cmd.ci_empties);
        scope.dynamic_scalar |= cmd.dynamic_scalar;
        scope.dynamic_unset |= cmd.dynamic_unset;
    }
}
