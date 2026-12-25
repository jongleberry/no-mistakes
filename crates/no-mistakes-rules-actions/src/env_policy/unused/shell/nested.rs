use super::{scan_nested, ScopeScan};
use crate::download_integrity::words::{self, Word};

pub(super) fn scan_shell_command(
    name: &str,
    command: &words::Command,
    at: usize,
    scan: &mut ScopeScan,
    depth: usize,
) {
    let args = &command.words[at + 1..];
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let text = word.text.as_str();
        if !text.starts_with('-') {
            return;
        }
        let clustered = text
            .strip_prefix('-')
            .filter(|body| !body.starts_with('-'))
            .is_some_and(|body| body.contains('c'));
        if text == "-c" || text == "--command" || clustered {
            if clustered
                && text
                    .strip_prefix('-')
                    .is_some_and(|body| !body.ends_with('c') && body.contains('c'))
            {
                scan.hide(format!(
                    "uses unsupported clustered `{name}` options, so nested shell environment reads cannot be proven absent"
                ));
                return;
            }
            let Some(operand) = args.get(index + 1) else {
                scan.hide(format!(
                    "uses `{name} -c` without a literal script operand, so nested shell environment reads cannot be proven absent"
                ));
                return;
            };
            if dynamic_word(operand, command.dynamic) && !operand.script_commands_are_written() {
                scan.hide(format!(
                    "passes a dynamic script to `{name} -c`, so nested shell environment reads cannot be proven absent"
                ));
                if !operand.holds_escaped_quotes() {
                    return;
                }
            }
            // The shell that the command starts is a Bourne one.
            let outer = std::mem::take(&mut scan.literal_backslash);
            scan_nested(&operand.script(), scan, depth + 1);
            scan.literal_backslash = outer;
            return;
        }
        index += 1 + usize::from(matches!(text, "-o" | "-O" | "--rcfile" | "--init-file"));
    }
}

fn dynamic_word(word: &Word, command_dynamic: bool) -> bool {
    word.bare_expansion.is_some()
        || word.quoted_expansion.is_some()
        || word.expansion_may_split
        || word.text.contains("${{")
        || (command_dynamic && (word.text.contains('$') || word.text.contains('`')))
}
