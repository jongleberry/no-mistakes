pub(super) struct Word {
    pub(super) text: String,
    pub(super) line: usize,
    pub(super) dynamic: bool,
    pub(super) append_assignment: bool,
    pub(super) may_split: bool,
}

#[derive(Default)]
pub(super) struct Command {
    pub(super) words: Vec<Word>,
    pub(super) dynamic: bool,
}

mod tokenize;

pub(super) fn commands(script: &str) -> Vec<Command> {
    tokenize::commands(script, false)
}

/// As [`commands`], but a word also keeps its command substitution text, so
/// a `$(pwd)` mount source can be read.
pub(super) fn commands_with_substitutions(script: &str) -> Vec<Command> {
    tokenize::commands(script, true)
}

// Only an unquoted array append is conclusive. A quoted "name+=($suffix)"
// can be an executable, and plain name+=value depends on the shell.
fn starts_append(chars: &[char]) -> bool {
    let [first, rest @ ..] = chars else {
        return false;
    };
    if !first.is_ascii_alphabetic() && *first != '_' {
        return false;
    }
    let len = rest
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
        .count();
    rest[len..].starts_with(&['+', '=', '('])
}
