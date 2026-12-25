use crate::run_command_policy::judge::wrapper::order::{Runs, Shell};
use tree_sitter::Node;

/// What a builtin does to the order of the script, after its arguments ran.
pub(super) fn of(command: Node<'_>, source: &str, shell: &Shell) -> Option<Runs> {
    let name = command.child_by_field_name("name")?;
    let mut cursor = command.walk();
    let arguments: Vec<&str> = command
        .children_by_field_name("argument", &mut cursor)
        .map(|argument| &source[argument.byte_range()])
        .collect();
    // `break "$n"` is not known.
    let levels = arguments
        .first()
        .map_or(1, |levels| levels.parse().unwrap_or(0));
    Some(match &source[name.byte_range()] {
        "exit" => Runs::Exit,
        "return" => Runs::Return,
        // `exec x` replaces the shell. `exec >log` and `exec {lock}>file` do not.
        "exec" if arguments.iter().any(|word| !word.starts_with('{')) => {
            shell.execs.set(true);
            Runs::Exit
        }
        "break" => Runs::Break(levels),
        "continue" => Runs::Continue(levels),
        "wait" => Runs::Wait {
            all: arguments.is_empty(),
        },
        _ => return None,
    })
}
