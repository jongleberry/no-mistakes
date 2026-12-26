//! Script-file operands of a shell invocation.

use super::Word;

/// Index of the script file operand passed to a shell without `-c` or `-s`.
pub(crate) fn shell_file_operand(args: &[Word]) -> Option<usize> {
    let mut reads_string = false;
    let mut reads_stdin = false;
    let mut no_exec = false;
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let text = word.text();
        if text == "--" || text == "-" {
            return (!reads_string && !reads_stdin && !no_exec && index + 1 < args.len())
                .then_some(index + 1);
        }
        if !text.starts_with(['-', '+']) {
            return (!reads_string && !reads_stdin && !no_exec).then_some(index);
        }
        if matches!(text, "--rcfile" | "--init-file") {
            index += 2;
            continue;
        }
        if !text.starts_with("--") {
            if text.starts_with('-') {
                reads_string |= text.contains('c');
                reads_stdin |= text.contains('s');
                if text.contains('n') {
                    no_exec = true;
                }
            } else if text.contains('n') {
                no_exec = false;
            }
            if text.ends_with(['o', 'O']) {
                if args
                    .get(index + 1)
                    .is_some_and(|opt| opt.text() == "noexec")
                {
                    no_exec = text.starts_with('-');
                }
                index += 1;
            }
        }
        index += 1;
    }
    None
}
