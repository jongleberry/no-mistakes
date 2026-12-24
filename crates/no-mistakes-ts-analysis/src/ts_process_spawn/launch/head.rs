//! Finding the program an argument array runs, behind any package runner.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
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

const RUNNER_VAL_FLAGS: &[&str] = &[
    "-p",
    "--package",
    "-F",
    "--filter",
    "-C",
    "--dir",
    "--cwd",
    "--prefix",
    "-w",
    "--workspace",
    "--with",
    "--python",
];

pub(super) fn head<'a>(elements: &'a [Element], is_file: &dyn Fn(&str) -> bool) -> Head<'a> {
    let (mut index, mut behind_runner) = (0, false);
    while let Some(element) = elements.get(index) {
        let Element::Word(word) = element else {
            return Head::Unreadable(index + 1);
        };
        // A project file runs itself, whatever its name is.
        if looks_like_file_path(word) && is_file(word) {
            return Head::Script(word);
        }
        let name = basename(word);
        // `bun x` is `bunx`.
        if name == "bun" && matches!(elements.get(index + 1), Some(Element::Word(x)) if x == "x") {
            index += 2;
            continue;
        }
        if let Some(runtime) = runtime(word) {
            return Head::Runtime(runtime, name, index + 1);
        }
        if !matches!(
            name,
            "npx" | "bunx" | "pnpm" | "yarn" | "npm" | "uv" | "env"
        ) {
            // Behind a runner a bare name is a package's binary or script.
            if behind_runner && !looks_like_file_path(word) {
                return Head::Nothing;
            }
            return Head::Script(word);
        }
        behind_runner = true;
        index = after_runner(name, elements, index + 1);
    }
    Head::Nothing
}

/// Skips a package runner's own flags and verbs.
fn after_runner(name: &str, elements: &[Element], mut index: usize) -> usize {
    while let Some(Element::Word(word)) = elements.get(index) {
        let word = word.as_str();
        let verb = match name {
            "pnpm" | "yarn" => matches!(word, "exec" | "dlx" | "run"),
            "npm" => matches!(word, "exec" | "dlx"),
            "uv" => word == "run",
            _ => false,
        };
        index += if RUNNER_VAL_FLAGS.contains(&word) || (name == "yarn" && word == "workspace") {
            2
        } else if word.starts_with('-') || verb || (name == "env" && word.contains('=')) {
            1
        } else {
            break;
        };
    }
    index
}
