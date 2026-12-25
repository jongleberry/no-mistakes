//! Finding the program an argument array runs, behind any package runner.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{runtime, Runtime};
use super::folder::Folder;
pub(super) use super::runners::{after_runner, is_runner, program};
use super::Element;

pub(super) enum Head<'a> {
    /// A known runtime, its name and where its own arguments start.
    Runtime(Runtime, &'a str, usize),
    /// The command is the script itself, if it names a file.
    Script(&'a str),
    /// The command cannot be read; the rest starts here.
    Unreadable(usize),
    Nothing,
}

/// What an array runs, the folder its runners moved to, and where it was found.
pub(super) fn head<'a>(
    elements: &'a [Element],
    is_file: &dyn Fn(&str) -> bool,
) -> (Head<'a>, Folder, usize) {
    let (mut index, mut behind_runner) = (0, false);
    let mut folder = Folder::Same;
    while let Some(element) = elements.get(index) {
        let Element::Word(word) = element else {
            return (Head::Unreadable(index + 1), folder, index);
        };
        // A project file runs itself, whatever its name is.
        if looks_like_file_path(word) && is_file(&folder.path(word)) {
            return (Head::Script(word), folder, index);
        }
        let (name, last) = program(elements, index, word);
        // `bun x` is `bunx`, which `runtime` does not know.
        if let Some(runtime) = runtime(word).filter(|_| name != "bunx") {
            return (Head::Runtime(runtime, name, index + 1), folder, index);
        }
        if !is_runner(name) {
            // Behind a runner a bare name is a package's binary or script.
            let head = if behind_runner && !looks_like_file_path(word) {
                Head::Nothing
            } else {
                Head::Script(word)
            };
            return (head, folder, index);
        }
        behind_runner = true;
        let (next, own) = after_runner(name, elements, last + 1);
        (index, folder) = (next, folder.then(own));
    }
    (Head::Nothing, folder, index)
}

/// The runners a command string starts with: where the command they run
/// begins, and the folder they moved to.
pub(super) fn runner_prefix(
    elements: &[Element],
    is_file: &dyn Fn(&str) -> bool,
) -> (usize, Folder) {
    // `NODE_ENV=test uv run …`
    let assignments = elements.iter().take_while(|element| {
        matches!(element, Element::Word(word) if word.contains('=') && !word.starts_with('-'))
    });
    let (mut index, mut folder) = (assignments.count(), Folder::Same);
    while let Some(Element::Word(word)) = elements.get(index) {
        let (name, last) = program(elements, index, word);
        if !is_runner(name) || (looks_like_file_path(word) && is_file(&folder.path(word))) {
            break;
        }
        let (next, own) = after_runner(name, elements, last + 1);
        (index, folder) = (next, folder.then(own));
    }
    (index, folder)
}
