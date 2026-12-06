use super::super::lex::Word;
use super::assign;
use super::condition;
use super::state::{ArrayState, State, UnanalyzableReason};
use super::write_sets::WriteSets;

pub(super) fn inspect_word<'a>(
    word: &Word<'a>,
    state: &State,
    expansion_state: &mut Option<State>,
    write_sets: &WriteSets,
    is_standalone_assignment: bool,
    mut record_hit: impl FnMut(&'a str, usize),
    warnings: &mut Vec<(usize, String)>,
) {
    if word.refs.is_empty() {
        apply_inline_writes(word, state, expansion_state, write_sets);
    } else {
        let mut writes = Vec::new();
        condition::collect_word_writes_with_offsets(word, &mut |offset, name| {
            writes.push((offset, name.map(str::to_owned)));
        });
        write_sets
            .arithmetic_dependencies
            .inline_written_by_with_offsets(word, |offset, name| {
                writes.push((offset, name.map(str::to_owned)));
            });
        writes.sort_by_key(|(offset, _)| *offset);
        let mut write_idx = 0;
        for array_ref in word.refs.iter().copied() {
            while let Some((write_offset, name)) = writes.get(write_idx) {
                if *write_offset >= array_ref.offset {
                    break;
                }
                expansion_state
                    .get_or_insert_with(|| state.clone())
                    .apply_arithmetic_write(name.as_deref(), |_| {});
                write_idx += 1;
            }
            let reference_state = expansion_state.as_ref().unwrap_or(state);
            record(
                reference_state,
                array_ref.name,
                array_ref.line,
                || record_hit(array_ref.name, array_ref.line),
                warnings,
            );
        }
        for (_, name) in &writes[write_idx..] {
            expansion_state
                .get_or_insert_with(|| state.clone())
                .apply_arithmetic_write(name.as_deref(), |_| {});
        }
    }
    if is_standalone_assignment {
        let mut write = |name: Option<&str>| {
            expansion_state
                .get_or_insert_with(|| state.clone())
                .apply_arithmetic_write(name, |_| {});
        };
        write_sets
            .arithmetic_dependencies
            .written_by(std::slice::from_ref(word), &mut write);
        if let Some(assignment) = assign::array_assignment(word.raw) {
            assign::remember_array(
                expansion_state.get_or_insert_with(|| state.clone()),
                word,
                assignment,
                false,
                false,
                &mut Vec::new(),
            );
        }
    }
}

fn apply_inline_writes(
    word: &Word<'_>,
    state: &State,
    expansion_state: &mut Option<State>,
    write_sets: &WriteSets,
) {
    let mut write = |name: Option<&str>| {
        expansion_state
            .get_or_insert_with(|| state.clone())
            .apply_arithmetic_write(name, |_| {});
    };
    condition::collect_word_writes(word, &mut write);
    write_sets
        .arithmetic_dependencies
        .inline_written_by(word, write);
}

pub(super) fn record(
    state: &State,
    name: &str,
    line: usize,
    record_hit: impl FnOnce(),
    warnings: &mut Vec<(usize, String)>,
) {
    let cause = match state.arrays.get(name).copied() {
        Some(ArrayState::MaybeEmpty) if state.guarded_maybe.contains(name) => {
            "under guarding condition"
        }
        Some(ArrayState::Empty | ArrayState::MaybeEmpty) => {
            record_hit();
            return;
        }
        _ => match state.unanalyzable.get(name) {
            Some(UnanalyzableReason::LoopWidening) => "after loop widening",
            Some(UnanalyzableReason::DynamicUnset) => "after dynamic `unset`",
            Some(UnanalyzableReason::MapfileCallback) => "after `mapfile -C` callback",
            Some(UnanalyzableReason::ArithmeticWrite) => "after arithmetic array write",
            None => return,
        },
    };
    warnings.push((
        line,
        format!("array `{name}` safety could not be proved {cause}; guard with ${{{name}[@]+...}}"),
    ));
}
