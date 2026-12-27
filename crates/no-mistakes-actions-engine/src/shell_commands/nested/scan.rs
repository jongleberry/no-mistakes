use super::super::{Text, Word};
use super::{nested_text, NestedScript};

mod arguments;
mod command;
mod git;
pub(in crate::shell_commands) use arguments::plain_argument_positions;
pub(super) use command::{scan_command_position, scan_executable};

fn quoted(word: &Word) -> NestedScript {
    nested_text(word.value.clone(), std::slice::from_ref(word))
}

pub(in crate::shell_commands) fn joined(words: &[Word]) -> Option<NestedScript> {
    (!words.is_empty())
        .then(|| nested_text(Text::join(words.iter().map(|word| &word.value)), words))
}

/// The operand of `-c` and whether positional arguments follow it, also in a
/// cluster such as `-euo pipefail -c` or `-lc`.
pub(in crate::shell_commands) fn shell_script(args: &[Word]) -> Option<(&Word, bool)> {
    let mut reads_string = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let text = word.text();
        if text == "--" {
            let script = args.next().filter(|_| reads_string)?;
            return Some((script, args.next().is_some()));
        }
        if !text.starts_with(['-', '+']) || text.len() == 1 {
            return reads_string.then(|| (word, args.next().is_some()));
        }
        if !text.starts_with("--") {
            reads_string |= text.starts_with('-') && text.contains('c');
            if text.ends_with(['o', 'O']) {
                args.next();
            }
        }
    }
    None
}

pub(in crate::shell_commands) fn command_option(args: &[Word]) -> Option<NestedScript> {
    const LONG: &str = "--command=";
    for (index, word) in args.iter().enumerate() {
        if word.text().starts_with(LONG) {
            return Some(nested_text(
                word.value.slice(LONG.len()..word.text().len()),
                std::slice::from_ref(word),
            ));
        }
        let short = word.text().starts_with('-') && !word.text().starts_with("--");
        if word.text() == "--command" || (short && word.text().ends_with('c')) {
            return args.get(index + 1).map(quoted);
        }
    }
    None
}

/// The words after the `ssh` options and host.
pub(in crate::shell_commands) fn ssh_command(args: &[Word]) -> &[Word] {
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let Some(flags) = word.text().strip_prefix('-') else {
            break;
        };
        // In a cluster such as `-qi` the first letter that needs a value takes
        // the rest of the word, or the next word when it is the last letter.
        let value = flags.find(|flag| "BbcDEeFIiJLlmOoPpQRSWw".contains(flag));
        let takes_value = value.is_some_and(|at| at + 1 == flags.len());
        index += 1 + usize::from(takes_value);
    }
    args.get(index + 1..).unwrap_or(&[])
}
