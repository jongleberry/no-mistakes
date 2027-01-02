use super::super::super::lex::{identifier, Word};
use super::super::assign::{array_assignment, remember_array};
use super::super::case_unset::CaseUnsetCtx;
use super::super::guard::flag;
use super::super::state::State;
use std::iter::Peekable;

pub(super) fn remember_export<'w, 'a: 'w>(
    readonly: bool,
    mut command: Peekable<impl Iterator<Item = &'w Word<'a>>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let mut display = false;
    command.next();
    while let Some((on, flags)) = command.peek().and_then(|word| flag(word.raw)) {
        display |= on && flags.contains(['p', 'f']);
        command.next();
    }
    if display {
        return;
    }
    command.next_if(|word| word.raw == "--");
    for word in command {
        if let Some(a) = array_assignment(word.raw) {
            if readonly {
                block_static_var(state, a.0);
            }
            remember_array(state, word, a, false, false, case_ctx);
        } else if readonly && identifier(word.raw) {
            block_static_var(state, word.raw);
        }
    }
}

fn block_static_var(state: &mut State, name: &str) {
    state.static_blocked.insert(name.to_owned());
    state.static_elements.remove(name);
}

pub(super) fn remember_declare<'w, 'a: 'w>(
    local_kw: bool,
    in_function: bool,
    mut command: Peekable<impl Iterator<Item = &'w Word<'a>>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let (mut array, mut global, mut display, mut nameref, mut block) =
        (false, false, false, false, false);
    command.next();
    while let Some((on, flags)) = command.peek().and_then(|word| flag(word.raw)) {
        if flags.contains(['a', 'A']) {
            array = on;
        }
        global |= on && flags.contains('g');
        nameref |= on && flags.contains('n');
        block |= on && flags.contains(['l', 'u', 'i', 'r', 'n']);
        display |= on && flags.contains(['p', 'f', 'F']);
        command.next();
    }
    if display {
        return;
    }
    if nameref {
        state.nameref_seen = true;
        state.static_elements.clear();
        state.record_dynamic_unset();
        state.record_dynamic_scalar();
    }
    let is_local = local_kw || (in_function && !global);
    command.next_if(|word| word.raw == "--");
    for word in command {
        if identifier(word.raw) {
            if is_local {
                state.redeclare_local(word.raw, array);
            } else if array && !state.arrays.contains_key(word.raw) {
                state.write_array(word.raw, false, false, true);
            }
            if block {
                block_static_var(state, word.raw);
            }
            case_ctx.invalidate(word.raw);
        } else if let Some(a) = array_assignment(word.raw) {
            if block {
                block_static_var(state, a.0);
            }
            remember_array(state, word, a, array, is_local, case_ctx);
        }
    }
}
