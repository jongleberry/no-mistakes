use super::super::lex::{command_words, identifier, Word};
use super::super::read_targets::{targets, Targets};
use super::assign::{array_assignment, forget_unset, remember_array};
use super::case_unset::CaseUnsetCtx;
use super::condition;
use super::guard::{flag, nounset};
use super::state::{ArrayState, State};
use std::iter::Peekable;

pub(super) fn remember_command(
    words: &[Word<'_>],
    in_function: bool,
    callback_known: bool,
    arithmetic: &condition::ArithmeticValues,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let assignments: Option<Vec<_>> = command_words(words)
        .map(|word| array_assignment(word.raw).map(|assignment| (word, assignment)))
        .collect();
    if let Some(assignments) = assignments {
        for (word, assignment) in assignments {
            remember_arithmetic(std::slice::from_ref(word), arithmetic, state, case_ctx);
            remember_array(state, word, assignment, false, false, case_ctx);
        }
        for word in words.iter().filter(|word| word.redirect) {
            remember_arithmetic(std::slice::from_ref(word), arithmetic, state, case_ctx);
        }
        return;
    }
    remember_arithmetic(words, arithmetic, state, case_ctx);
    if let Some(read) = targets(words) {
        remember_read_targets(read, callback_known, state, case_ctx);
        return;
    }
    let mut command = command_words(words)
        .skip_while(|word| array_assignment(word.raw).is_some())
        .peekable();
    let Some(first) = command.peek() else {
        return;
    };
    match first.raw {
        "set" => {
            if let Some(active) = nounset(command.skip(1)) {
                state.set_nounset(active);
            }
        }
        "shopt" => remember_shopt(command.skip(1), state),
        "unset" => forget_unset(command.skip(1), state, case_ctx),
        "eval" => {
            state.record_dynamic_unset();
            state.record_dynamic_scalar();
        }
        "export" | "readonly" => remember_export(command, state, case_ctx),
        "declare" | "typeset" | "local" => {
            remember_declare(first.raw == "local", in_function, command, state, case_ctx);
        }
        _ => {}
    }
}

fn remember_arithmetic(
    words: &[Word<'_>],
    arithmetic: &condition::ArithmeticValues,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let mut write = |name: Option<&str>| {
        state.apply_arithmetic_write(name, |name| case_ctx.invalidate_arithmetic(name));
    };
    condition::collect_arithmetic_writes(words, &mut write);
    arithmetic.written_by(words, write);
}

fn remember_read_targets(
    read: Targets,
    callback_known: bool,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    for name in read.names {
        let nonempty = read.keep && state.arrays.get(&name) == Some(&ArrayState::Nonempty);
        state.write_array(&name, nonempty, false, read.keep);
        if !nonempty {
            state.set_known(&name, ArrayState::MaybeEmpty);
        }
        case_ctx.invalidate(&name);
    }
    for scalar in read.scalars {
        state.touch(&scalar);
        if state.arrays.get(&scalar) == Some(&ArrayState::Empty) {
            state.set_known(&scalar, ArrayState::MaybeEmpty);
        }
        case_ctx.invalidate(&scalar);
    }
    if read.dynamic_scalar {
        state.record_dynamic_scalar();
    }
    if read.callback.is_some() && !callback_known {
        state.record_mapfile_callback();
    }
}

fn remember_shopt<'w, 'a: 'w>(words: impl Iterator<Item = &'w Word<'a>>, state: &mut State) {
    let (mut enable, mut disable, mut has_nocasematch) = (false, false, false);
    for word in words {
        if let Some((on, f)) = flag(word.raw) {
            enable |= on && f.contains('s');
            disable |= on && f.contains('u');
        } else if word.raw == "nocasematch" {
            has_nocasematch = true;
        }
    }
    if enable || disable {
        state.conditional.clear();
        if has_nocasematch {
            state.nocasematch = enable && !disable;
        }
    }
}

fn remember_export<'w, 'a: 'w>(
    mut command: Peekable<impl Iterator<Item = &'w Word<'a>>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let mut display = false;
    command.next();
    while let Some((enable, flags)) = command.peek().and_then(|word| flag(word.raw)) {
        display |= enable && flags.contains(['p', 'f']);
        command.next();
    }
    if display {
        return;
    }
    command.next_if(|word| word.raw == "--");
    for word in command {
        if let Some(assignment) = array_assignment(word.raw) {
            remember_array(state, word, assignment, false, false, case_ctx);
        }
    }
}

fn remember_declare<'w, 'a: 'w>(
    local_kw: bool,
    in_function: bool,
    mut command: Peekable<impl Iterator<Item = &'w Word<'a>>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let (mut array, mut global, mut display, mut nameref, mut case_changing) =
        (false, false, false, false, false);
    command.next();
    while let Some((enable, flags)) = command.peek().and_then(|word| flag(word.raw)) {
        if flags.contains(['a', 'A']) {
            array = enable;
        }
        if flags.contains('g') {
            global = enable;
        }
        if flags.contains('n') {
            nameref = enable;
        }
        if flags.contains(['l', 'u']) {
            case_changing = enable;
        }
        display |= enable && flags.contains(['p', 'f', 'F']);
        command.next();
    }
    if display {
        return;
    }
    if nameref {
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
            if case_changing {
                state.static_elements.remove(word.raw);
            }
            case_ctx.invalidate(word.raw);
        }
        if let Some(assignment) = array_assignment(word.raw) {
            remember_array(state, word, assignment, array, is_local, case_ctx);
            if case_changing {
                state.static_elements.remove(assignment.0);
            }
        }
    }
}
