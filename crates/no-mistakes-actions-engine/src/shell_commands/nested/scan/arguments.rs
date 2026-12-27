//! Positions that are plainly arguments to a printer, interpreter, or shell.

use super::super::super::nested::positions::executable_positions;
use crate::shell_commands::Word;
use rustc_hash::FxHashSet;

/// Later words of a command whose executable consumes them as data or script
/// arguments. The executable itself stays scanable; only positions behind it
/// are data. Words such as the service or object name in `docker compose exec
/// node sh` are not executables, so they never suppress the shell after them.
pub(in crate::shell_commands) fn plain_argument_positions(words: &[Word]) -> FxHashSet<usize> {
    let executables = executable_positions(words);
    let plain_start = words
        .iter()
        .enumerate()
        .filter(|(index, _)| executables.contains(index))
        .filter(|(_, word)| consumes_following_arguments(word))
        .map(|(index, _)| index)
        .min();
    match plain_start {
        Some(start) => (start + 1..words.len()).collect(),
        None => FxHashSet::default(),
    }
}

fn consumes_following_arguments(word: &Word) -> bool {
    if assignment(word.text()) {
        return false;
    }
    let base = word.base_name();
    matches!(
        base,
        "echo" | "printf" | "python" | "python3" | "node" | "nodejs" | "ruby" | "perl"
    ) || super::super::super::nested::is_shell(base)
}

fn assignment(text: &str) -> bool {
    let Some((name, _)) = text.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.chars().enumerate().all(|(index, ch)| {
            ch == '_' || ch.is_ascii_alphabetic() || (index > 0 && ch.is_ascii_digit())
        })
}
