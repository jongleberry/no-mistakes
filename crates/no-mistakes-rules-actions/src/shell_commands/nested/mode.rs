//! Failure behavior explicitly selected by a nested shell invocation.

use super::{is_shell, positions};
use crate::shell_commands::{Command, Word};

/// The failure behavior of a shell this command starts explicitly. Shells do
/// not inherit `-e` or `pipefail` from their parent, so only options written
/// in the invocation prove them.
pub(crate) fn invoked_shell_mode(command: &Command) -> Option<(bool, bool)> {
    let executable = positions::executable(&command.words, 0)?;
    let word = command.words.get(executable)?;
    if !is_shell(word.base_name()) {
        return None;
    }
    Some(shell_options_mode(&command.words[executable + 1..]))
}

fn shell_options_mode(args: &[Word]) -> (bool, bool) {
    let mut errexit = false;
    let mut pipefail = false;
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let text = word.text();
        if text == "--" || !text.starts_with(['-', '+']) || text.len() == 1 {
            break;
        }
        if text.starts_with("--") || !word.literal {
            return (false, false);
        }
        let enable = text.starts_with('-');
        let flags = &text[1..];
        let mut option_value = None;
        for (at, flag) in flags.char_indices() {
            match flag {
                'e' => errexit = enable,
                'o' => {
                    let attached = &flags[at + 1..];
                    option_value = Some(if attached.is_empty() {
                        args.get(index + 1).map(Word::text)
                    } else {
                        Some(attached)
                    });
                    break;
                }
                'c' => break,
                _ => {}
            }
        }
        if let Some(value) = option_value.flatten() {
            match value {
                "errexit" => errexit = enable,
                "pipefail" => pipefail = enable,
                _ => {}
            }
            if flags.ends_with('o') {
                index += 1;
            }
        }
        index += 1;
    }
    (errexit, pipefail)
}
