//! The options of the wrappers that start the command after them.

use crate::launchers::{launcher, nice, Launcher, Step};

fn wrapper(name: &str) -> Option<Launcher> {
    match name {
        // `env -S` holds the command itself, so no table lists it.
        "command" | "env" | "nohup" | "sudo" | "time" => launcher(name),
        _ => nice(name),
    }
}

pub(super) fn is_wrapper(name: &str) -> bool {
    wrapper(name).is_some()
}

/// How many words the option `word` of the wrapper `name` takes.
pub(super) fn option_words(name: &str, word: &str) -> usize {
    match wrapper(name).map(|wrapper| wrapper.step(word)) {
        Some(Step::Option(words)) => words,
        _ => 1,
    }
}
