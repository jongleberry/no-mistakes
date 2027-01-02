use super::super::lex::{command_words, Word};
use super::super::read_targets::{targets, Targets};
use super::assign::{array_assignment, forget_unset, remember_array};
use super::case_unset::CaseUnsetCtx;
use super::condition;
use super::guard::{flag, nounset};
use super::state::{ArrayState, State};
use declare::{remember_declare, remember_export};

mod declare;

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
        "export" | "readonly" => {
            remember_export(first.raw == "readonly", command, state, case_ctx);
        }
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
