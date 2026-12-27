pub(super) struct Word {
    pub(super) text: String,
    pub(super) line: usize,
    pub(super) dynamic: bool,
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
