use super::super::{echo_stdout, printf_stdout, Printer, Stdout, Word};
use crate::shell_commands::parse;

// A later numbered read must not hide an earlier ordinary one.
#[derive(Default)]
pub(super) struct LastRead {
    plain: usize,
    numbered: usize,
}

impl LastRead {
    pub(super) fn record(&mut self, offset: usize, numbered: bool) {
        let last = if numbered {
            &mut self.numbered
        } else {
            &mut self.plain
        };
        *last = (*last).max(offset);
    }

    pub(super) fn may_run(&self, write: usize, printer: &Printer, args: &[Word]) -> bool {
        self.plain > write || self.numbered > write && may_run(printer, args)
    }
}

pub(super) fn numbers_lines(args: &[Word]) -> bool {
    args.iter().take_while(|arg| arg.text() != "--").any(|arg| {
        let flag = arg.text();
        arg.literal
            && (matches!(flag, "--number" | "--number-nonblank")
                || flag
                    .strip_prefix('-')
                    .is_some_and(|s| !s.starts_with('-') && s.contains(['n', 'b'])))
    })
}

// A number replaces the command name only at the beginning of each line.
// Parse the formatted script so a quoted semicolon stays part of its argument.
fn may_run(printer: &Printer, args: &[Word]) -> bool {
    let output = match printer {
        Printer::Echo => echo_stdout(args),
        Printer::Printf => printf_stdout(args),
    };
    let Some(Stdout::Parsed(text)) = output else {
        return matches!(output, Some(Stdout::Unread(_)));
    };
    let Some(tree) = parse::tree(&text.text) else {
        return true;
    };
    let root = tree.root_node();
    let mut previous = None;
    for statement in root.named_children(&mut root.walk()) {
        if statement.kind() == "comment" {
            continue;
        }
        if statement.kind() != "command" || previous == Some(statement.start_position().row) {
            return true;
        }
        previous = Some(statement.end_position().row);
    }
    false
}
