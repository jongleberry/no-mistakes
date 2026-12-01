use super::state::{ArrayState, State, UnanalyzableReason};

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
