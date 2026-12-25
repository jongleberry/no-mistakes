//! Finding the program an argument array runs, behind any package runner.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
use super::folder::{folder_flag, Folder};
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

/// The flags of one package runner that take the next word, as its help says.
/// `-w` names a workspace for npm and takes nothing for pnpm.
fn runner_val_flags(runner: &str) -> &'static [&'static str] {
    match runner {
        "npm" => &[
            "--package",
            "-w",
            "--workspace",
            "--prefix",
            "-C",
            "--cache",
            "--userconfig",
            "--registry",
            "--loglevel",
        ],
        "npx" => &[
            "-p",
            "--package",
            "-w",
            "--workspace",
            "--prefix",
            "--cache",
            "--userconfig",
            "--registry",
            "--loglevel",
        ],
        "pnpm" => &[
            "-F",
            "--filter",
            "-C",
            "--dir",
            "--env-file",
            "--package",
            "--store-dir",
        ],
        "yarn" => &["--cwd", "-p", "--package", "--mutex"],
        "bunx" => &[
            "-p",
            "--package",
            "--cwd",
            "--env-file",
            "--minimum-release-age",
            "--registry",
            "--ca",
            "--cafile",
        ],
        "uv" => &[
            "--env-file",
            "-w",
            "--with",
            "--with-editable",
            "--with-requirements",
            "-p",
            "--python",
            "--package",
            "--extra",
            "--group",
            "--directory",
            "--project",
            "--config-file",
            "--cache-dir",
            "--index-url",
            "--color",
        ],
        "env" => &["-u", "--unset", "-C", "--chdir", "-a", "--argv0"],
        _ => &[],
    }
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

/// The program's name and its last word: `bun x` is one program, `bunx`.
fn program<'a>(elements: &[Element], index: usize, word: &'a str) -> (&'a str, usize) {
    let name = basename(word);
    if name == "bun" && matches!(elements.get(index + 1), Some(Element::Word(x)) if x == "x") {
        ("bunx", index + 1)
    } else {
        (name, index)
    }
}

fn is_runner(name: &str) -> bool {
    matches!(
        name,
        "npx" | "bunx" | "pnpm" | "yarn" | "npm" | "uv" | "env"
    )
}

/// Skips a package runner's own flags and verbs, and reads its folder flag.
/// The last folder flag of one program counts.
pub(super) fn after_runner(name: &str, elements: &[Element], mut index: usize) -> (usize, Folder) {
    let mut folder = Folder::Same;
    while let Some(Element::Word(word)) = elements.get(index) {
        let word = word.as_str();
        if let Some(named) = folder_flag(name, word, elements.get(index + 1)) {
            folder = named;
        }
        let verb = match name {
            "pnpm" | "yarn" => matches!(word, "exec" | "dlx" | "run"),
            "npm" => matches!(word, "exec" | "dlx"),
            "uv" => word == "run",
            _ => false,
        };
        index +=
            if runner_val_flags(name).contains(&word) || (name == "yarn" && word == "workspace") {
                2
            } else if word.starts_with('-') || verb || (name == "env" && word.contains('=')) {
                1
            } else {
                break;
            };
    }
    (index, folder)
}
