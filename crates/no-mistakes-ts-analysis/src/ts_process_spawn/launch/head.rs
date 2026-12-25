//! Finding the program an argument array runs, behind any package runner.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
use super::folder::Folder;
pub(super) use super::runners::{after_runner, is_runner, program};
use super::words::skip_quoted_tail;
use super::{argv_launch, runtime_launch, Element, Launch, Unreadable};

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
        let (next, own) = after_runner(name, elements, last + 1, false);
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
    // `NODE_ENV=test uv run …` and `MSG="hello world" pnpm -C app …`
    let (mut index, mut folder) = (0, Folder::Same);
    while let Some(Element::Word(word)) = elements.get(index) {
        if word.contains('=') && !word.starts_with('-') {
            index = skip_quoted_tail(elements, index + 1, word);
        } else {
            break;
        }
    }
    while let Some(Element::Word(word)) = elements.get(index) {
        let clean = word.trim_start_matches('(');
        let (name, last) = program(elements, index, clean);
        if !is_runner(name) || (looks_like_file_path(clean) && is_file(&folder.path(clean))) {
            break;
        }
        let (next, own) = after_runner(name, elements, last + 1, true);
        (index, folder) = (next, folder.then(own));
    }
    (index, folder)
}

/// `c8 node x.ts` and `bundle exec ruby x.rb`: in a `Bun.spawn` array an
/// unlisted program in front of a known runtime runs what follows it. When
/// `stop_at_flag` is true (an unreadable head not behind a listed wrapper),
/// scanning stops at the first flag so flag values such as `--target node` are
/// never taken as a runtime.
pub(super) fn wrapped_launch(
    elements: &[Element],
    from: usize,
    unreadable: Unreadable,
    stop_at_flag: bool,
    is_file: &dyn Fn(&str) -> bool,
) -> Option<Launch> {
    if unreadable != Unreadable::KeepLink {
        return None;
    }
    let mut after_flag = false;
    for (index, element) in elements.iter().enumerate().skip(from) {
        let Element::Word(word) = element else {
            after_flag = false;
            continue;
        };
        if word.starts_with('-') {
            if stop_at_flag {
                return None;
            }
            after_flag = !word.contains('=') && word != "--";
            continue;
        }
        // A runner that changes the folder is read as a whole.
        let moves = after_runner(basename(word), elements, index + 1, false).1;
        if !matches!(moves, Folder::Same) && runtime(word).is_none() {
            return Some(argv_launch(&elements[index..], unreadable, is_file));
        }
        if let Some(found) = runtime(word) {
            let launch = runtime_launch(
                &elements[index + 1..],
                found,
                basename(word),
                unreadable,
                is_file,
            );
            if launch.script.is_some() || !launch.unreadable.is_empty() {
                return Some(launch);
            }
            after_flag = false;
            continue;
        }
        if (!after_flag && is_file(word)) || (stop_at_flag && looks_like_file_path(word)) {
            return None;
        }
        after_flag = false;
    }
    None
}
