use super::super::super::lex::{Boundary, CaseArm, Word};
use super::super::case_unset::{
    has_catchall, subject_vars_from_header, CaseLiterals, CaseUnsetCtx, ResolvedUnset,
};
use super::{Command, State};
use rustc_hash::{FxHashMap, FxHashSet};

enum CaseSlot {
    FnBarrier(
        FxHashMap<String, (String, bool)>,
        FxHashMap<String, Vec<String>>,
        FxHashSet<String>,
        bool,
    ),
    Case {
        literals: CaseLiterals,
        exhaustive: bool,
    },
}

#[derive(Default)]
pub(super) struct WriteCaseStack {
    slots: Vec<CaseSlot>,
    pub derived: FxHashMap<String, (String, bool)>,
    pub static_elements: FxHashMap<String, Vec<String>>,
    pub static_blocked: FxHashSet<String>,
    pub nocasematch: bool,
}

impl WriteCaseStack {
    pub fn command_state(&mut self, unconditional: bool) -> State {
        let mut state = State::collect_writes();
        state.derived_from = std::mem::take(&mut self.derived);
        state.static_blocked = std::mem::take(&mut self.static_blocked);
        state.static_elements = if unconditional {
            std::mem::take(&mut self.static_elements)
        } else {
            self.static_elements.clone()
        };
        state.nocasematch = self.nocasematch;
        state
    }

    pub fn open_isolated(&mut self, function: bool) {
        let (saved, saved_static) = if function {
            (
                std::mem::take(&mut self.derived),
                std::mem::take(&mut self.static_elements),
            )
        } else {
            (self.derived.clone(), self.static_elements.clone())
        };
        // Functions can inherit attributes, but expand arrays only when called.
        self.slots.push(CaseSlot::FnBarrier(
            saved,
            saved_static,
            self.static_blocked.clone(),
            self.nocasematch,
        ));
    }

    pub fn close_isolated(&mut self) {
        while let Some(slot) = self.slots.pop() {
            if let CaseSlot::FnBarrier(saved, saved_static, blocked, nocasematch) = slot {
                self.derived = saved;
                self.static_elements = saved_static;
                self.static_blocked = blocked;
                self.nocasematch = nocasematch;
                return;
            }
        }
    }

    pub fn track_command(&mut self, words: &[Word<'_>]) {
        let non_redir: Vec<&Word<'_>> = words.iter().filter(|w| !w.redirect).collect();
        let mut slice = non_redir.as_slice();
        while let Some((first, rest)) = slice.split_first() {
            match first.raw {
                "!" | "then" | "else" | "do" => slice = rest,
                "case" => {
                    let vars = subject_vars_from_header(rest, &self.derived);
                    self.slots.push(CaseSlot::Case {
                        literals: CaseLiterals::new(vars),
                        exhaustive: false,
                    });
                    return;
                }
                "esac" => {
                    if matches!(self.slots.last(), Some(CaseSlot::Case { .. })) {
                        self.slots.pop();
                    }
                    return;
                }
                _ => return,
            }
        }
    }

    pub fn pattern(&mut self, words: &[Word<'_>]) {
        if let Some(CaseSlot::Case {
            literals,
            exhaustive,
        }) = self.slots.last_mut()
        {
            let already = *exhaustive;
            if has_catchall(words) {
                *exhaustive = true;
            }
            literals.pattern(words, already, self.nocasematch);
        }
    }

    pub fn invalidate_pattern_var(&mut self, var: Option<&str>) {
        if let Some(CaseSlot::Case { literals, .. }) = self.slots.last_mut() {
            literals.invalidate_subject_var(var);
        }
        self.invalidate_arithmetic(var);
    }

    pub fn arm_end(&mut self, kind: CaseArm) {
        if let Some(CaseSlot::Case { literals, .. }) = self.slots.last_mut() {
            literals.arm_end(kind, false);
        }
    }
}

impl CaseUnsetCtx for WriteCaseStack {
    fn resolve(&self, var: &str) -> Option<ResolvedUnset> {
        for slot in self.slots.iter().rev() {
            match slot {
                CaseSlot::FnBarrier(..) => return None,
                CaseSlot::Case { literals, .. } => {
                    if let Some(resolved) = literals.resolve(var) {
                        return Some(resolved);
                    }
                }
            }
        }
        None
    }

    fn invalidate_arithmetic(&mut self, var: Option<&str>) {
        match var {
            Some(name) => {
                self.static_elements.remove(name);
            }
            None => self.static_elements.clear(),
        }
        for slot in self.slots.iter_mut().rev() {
            match slot {
                CaseSlot::FnBarrier(..) => return,
                CaseSlot::Case { literals, .. } => literals.invalidate_var(var),
            }
        }
    }
}

pub(super) fn invalidate_static(
    map: &mut FxHashMap<String, Vec<String>>,
    touches: &FxHashSet<String>,
    empties: &FxHashSet<String>,
    ci_empties: &FxHashSet<String>,
    clear_all: bool,
) {
    if clear_all {
        map.clear();
        return;
    }
    for name in touches.iter().chain(empties) {
        map.remove(name);
    }
    for lower in ci_empties {
        map.retain(|k, _| !k.eq_ignore_ascii_case(lower));
    }
}

pub(super) fn is_function_header(commands: &[Command<'_>], index: usize) -> bool {
    if commands[index].words.is_empty() {
        return false;
    }
    commands[index + 1..]
        .iter()
        .find(|cmd| !cmd.words.is_empty() || !matches!(cmd.boundary, Boundary::End))
        .is_some_and(|cmd| {
            matches!(
                cmd.boundary,
                Boundary::Open {
                    enters_function: true,
                    ..
                }
            )
        })
}
