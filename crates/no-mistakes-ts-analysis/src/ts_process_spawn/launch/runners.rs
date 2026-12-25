//! Package runners and ordinary command wrappers that forward to another program.

use super::super::runtime::basename;
use super::folder::{folder_flag, Folder};
use super::Element;

/// The flags of one runner or wrapper that take the next word.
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
        "dotenv" => &["-e", "--env", "-v", "--variable", "-c", "--cascade", "-p"],
        "nice" => &["-n", "--adjustment"],
        "time" => &["-f", "--format", "-o", "--output"],
        "timeout" => &["-k", "--kill-after", "-s", "--signal"],
        _ => &[],
    }
}

/// The program's name and its last word: `bun x` is one program, `bunx`.
pub(super) fn program<'a>(elements: &[Element], index: usize, word: &'a str) -> (&'a str, usize) {
    let name = basename(word);
    if name == "bun" && matches!(elements.get(index + 1), Some(Element::Word(x)) if x == "x") {
        ("bunx", index + 1)
    } else {
        (name, index)
    }
}

pub(super) fn is_runner(name: &str) -> bool {
    matches!(
        name,
        "npx"
            | "bunx"
            | "pnpm"
            | "yarn"
            | "npm"
            | "uv"
            | "env"
            | "cross-env"
            | "dotenv"
            | "nice"
            | "time"
            | "timeout"
    )
}

/// Skips a package runner's or wrapper's own flags and verbs, and reads its
/// folder flag. The last folder flag of one program counts.
pub(super) fn after_runner(name: &str, elements: &[Element], mut index: usize) -> (usize, Folder) {
    let mut folder = Folder::Same;
    while let Some(Element::Word(word)) = elements.get(index) {
        let word = word.as_str();
        if word == "--" {
            index += 1;
            break;
        }
        if let Some(named) = folder_flag(name, word, elements.get(index + 1)) {
            folder = named;
        }
        let verb = match name {
            "pnpm" | "yarn" => matches!(word, "exec" | "dlx" | "run"),
            "npm" => matches!(word, "exec" | "dlx"),
            "uv" => word == "run",
            _ => false,
        };
        let takes_value =
            runner_val_flags(name).contains(&word) || (name == "yarn" && word == "workspace");
        if takes_value {
            index += if matches!(elements.get(index + 1), Some(Element::Operator)) {
                1
            } else {
                2
            };
        } else if word.starts_with('-')
            || verb
            || (matches!(name, "env" | "cross-env") && word.contains('='))
        {
            index += 1;
        } else {
            break;
        }
    }
    if name == "timeout"
        && matches!(
            elements.get(index),
            Some(Element::Word(_) | Element::Unknown)
        )
    {
        index += 1;
    }
    (index, folder)
}
