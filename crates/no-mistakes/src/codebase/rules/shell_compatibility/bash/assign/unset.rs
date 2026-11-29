use super::super::super::lex::{identifier, Word};
use super::super::case_unset::{extract_single_var, CaseUnsetCtx};
use super::super::state::{ArrayState, State};
use super::{has_expansion, indexed_name, single_word};

pub(in super::super) fn forget_unset<'w, 'a: 'w>(
    words: impl Iterator<Item = &'w Word<'a>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let mut end_opts = false;
    let mut dynamic = false;
    for word in words {
        let parsed = single_word(word.raw);
        if !end_opts {
            if let Some(flag) = parsed.as_deref() {
                if !has_expansion(word.raw) {
                    if flag == "-v" {
                        continue;
                    }
                    if flag == "--" {
                        end_opts = true;
                        continue;
                    }
                    if flag.starts_with('-') {
                        return;
                    }
                }
            }
        }
        end_opts = true;
        match parsed {
            Some(operand) => {
                if let Some(name) = indexed_name(&operand) {
                    unset_element(state, name, case_ctx);
                } else if identifier(&operand) {
                    unset_name(state, &operand, case_ctx);
                } else if word.dynamic || has_expansion(word.raw) {
                    if let Some(resolved) = word
                        .raw
                        .starts_with('"')
                        .then(|| extract_single_var(word.raw))
                        .flatten()
                        .and_then(|var| case_ctx.resolve(var))
                    {
                        let case_insensitive = resolved.case_insensitive;
                        let single = resolved.names.len() == 1 && !case_insensitive;
                        for name in resolved.names {
                            if case_insensitive {
                                state.touch_ci_empty(&name);
                            }
                            if single {
                                unset_name(state, &name, case_ctx);
                            } else {
                                unset_element(state, &name, case_ctx);
                            }
                        }
                    } else {
                        dynamic = true;
                    }
                }
            }
            None => dynamic = true,
        }
    }
    if dynamic {
        state.record_dynamic_unset();
    }
}

fn unset_element(state: &mut State, name: &str, case_ctx: &mut dyn CaseUnsetCtx) {
    state.touch_empty(name);
    state.conditional.remove(name);
    if state
        .arrays
        .get(name)
        .is_some_and(|s| *s != ArrayState::Empty)
    {
        state.set_known(name, ArrayState::MaybeEmpty);
    }
    case_ctx.invalidate(name);
}

fn unset_name(state: &mut State, name: &str, case_ctx: &mut dyn CaseUnsetCtx) {
    if state.arrays.contains_key(name) {
        state.write(name, false);
    } else {
        state.touch_empty(name);
    }
    case_ctx.invalidate(name);
}
