use crate::run_command_policy::judge::wrapper::order::{flow::Jump, Runs};
use tree_sitter::Node;

/// What a builtin does to the order of the script, after its arguments ran.
pub(super) fn of(command: Node<'_>, source: &str) -> Option<Runs> {
    let name = command.child_by_field_name("name")?;
    let mut cursor = command.walk();
    let arguments: Vec<&str> = command
        .children_by_field_name("argument", &mut cursor)
        .map(|argument| &source[argument.byte_range()])
        .collect();
    let jump = match &source[name.byte_range()] {
        "exit" => Jump::Exit,
        "return" => Jump::Return,
        // `exec x` replaces the shell. `exec >log` and `exec {lock}>file` do not.
        "exec" if arguments.iter().any(|word| !word.starts_with('{')) => Jump::Exit,
        "break" | "continue" if !matches!(arguments[..], [] | ["1"]) => {
            return Some(Runs::AnyJump);
        }
        "break" => Jump::Break,
        "continue" => Jump::Continue,
        "wait" => {
            let all = arguments.is_empty();
            return Some(Runs::Wait { all });
        }
        _ => return None,
    };
    Some(Runs::Jump(jump))
}
