use super::super::state::{ArrayState, State};
use super::{Command, WriteSets};
use crate::shell_compatibility::lex::{Boundary, Lexer, Shell};

#[test]
fn isolated_case_assignment_keeps_the_parent_derivation() {
    let script = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/shell-compatibility/bash-arithmetic/isolated-case-derivation.sh"
    ));
    let commands = shell_commands(script);
    let writes = WriteSets::new(&commands);
    assert!(writes.emptied_after("items", 0));
    assert!(!writes.dynamic_unset_after(0));
}

#[test]
fn a_later_fill_weakens_an_empty_function_entry_array() {
    let script = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/shell-compatibility/bash-arithmetic/later-array-fill.sh"
    ));
    let commands = shell_commands(script);
    let open = commands
        .iter()
        .position(|command| {
            matches!(
                command.boundary,
                Boundary::Open {
                    function: Some(("show", true)),
                    ..
                }
            )
        })
        .expect("function boundary");
    let writes = WriteSets::new(&commands);
    let mut state = State::default();
    state.set_known("items", ArrayState::Empty);
    state.forget_nonempty_for_function(open, &writes);
    assert!(state.arrays["items"] == ArrayState::MaybeEmpty);
}

fn shell_commands(script: &str) -> Vec<Command<'_>> {
    let mut commands = Vec::new();
    Lexer::new(script, Shell::Bash).commands(|words, scope, boundary| {
        commands.push(Command {
            words,
            scope,
            boundary,
        });
    });
    commands
}
