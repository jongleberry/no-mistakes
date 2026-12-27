//! Positions a surrounding program plainly passes as data, not as commands.

use rustc_hash::FxHashSet;

use super::super::super::Word;
use super::super::is_shell;

/// Words after a printer, interpreter, or shell. Unknown programs are not
/// excluded: launchers such as `nice` and `stdbuf` pass those same positions
/// to a command they execute.
pub(in crate::shell_commands) fn plain_argument_positions(words: &[Word]) -> FxHashSet<usize> {
    let Some(index) = words.iter().position(|word| {
        matches!(
            word.base_name(),
            "echo" | "printf" | "python" | "python3" | "node" | "nodejs" | "ruby" | "perl"
        ) || is_shell(word.base_name())
    }) else {
        return FxHashSet::default();
    };
    (index + 1..words.len()).collect()
}
