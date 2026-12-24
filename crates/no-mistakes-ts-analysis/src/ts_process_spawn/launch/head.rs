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
        let bun_x =
            name == "bun" && matches!(elements.get(index + 1), Some(Element::Word(x)) if x == "x");
        let (name, last) = if bun_x {
            ("bunx", index + 1)
        } else {
            (name, index)
        };
        if let Some(runtime) = runtime(word).filter(|_| !bun_x) {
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
        index = after_runner(name, elements, last + 1);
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
        index +=
            if runner_val_flags(name).contains(&word) || (name == "yarn" && word == "workspace") {
                2
            } else if word.starts_with('-') || verb || (name == "env" && word.contains('=')) {
                1
            } else {
                break;
            };
    }
    index
}
