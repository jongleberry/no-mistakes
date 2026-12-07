use super::output::Event;
use rustc_hash::FxHashSet;

mod body;
mod emit;
mod heredoc;
mod span;
mod stdout;

pub(super) fn consume(
    lines: &[&str],
    index: usize,
    events: &mut Vec<Event>,
    outputs: &mut FxHashSet<String>,
) -> Option<usize> {
    span::scan(lines, index, events, outputs)
}
