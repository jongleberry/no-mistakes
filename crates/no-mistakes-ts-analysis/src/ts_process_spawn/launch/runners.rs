//! Package runners and ordinary command wrappers that forward to another program.

use super::super::runtime::{basename, runtime};
use super::flag::{is_nice_adjustment, is_timeout_duration};
use super::folder::{folder_flag, Folder};
use super::words::skip_quoted_tail;
use super::Element;

/// The flags of one runner or wrapper that take the next word.
/// `-w` names a workspace for npm and takes nothing for pnpm.
pub(super) fn runner_val_flags(runner: &str) -> &'static [&'static str] {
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
/// folder flag. The last folder flag of one program counts. `shell_quoted` is
/// true only for words split from a command string.
pub(super) fn after_runner(
    name: &str,
    elements: &[Element],
    mut index: usize,
    shell_quoted: bool,
) -> (usize, Folder) {
    let mut folder = Folder::Same;
    while let Some(Element::Word(word)) = elements.get(index) {
        let word = word.as_str();
        if word == "--" {
            index += 1;
            break;
        }
        let moved = folder_flag(name, word, elements.get(index + 1));
        let is_folder = moved.is_some();
        if let Some(named) = moved {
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
            let next = elements.get(index + 1);
            let skip_value = match (name, word) {
                ("nice", "-n" | "--adjustment") => is_nice_adjustment(next),
                ("timeout", "-k" | "--kill-after") => is_timeout_duration(next),
                ("dotenv", "-c" | "--cascade") => {
                    matches!(next, Some(Element::Word(w)) if !w.starts_with('-'))
                }
                ("dotenv" | "nice" | "time" | "timeout" | "env", _) if !is_folder => {
                    !matches!(next, None | Some(Element::Operator)) && !is_program_word(next)
                }
                _ => !matches!(next, None | Some(Element::Operator)),
            };
            index = match (skip_value, next) {
                (true, Some(Element::Word(val))) if shell_quoted => {
                    skip_quoted_tail(elements, index + 2, val)
                }
                (true, _) => index + 2,
                (false, _) => index + 1,
            };
        } else if matches!(name, "env" | "cross-env") && word.contains('=') {
            index = if shell_quoted {
                skip_quoted_tail(elements, index + 1, word)
            } else {
                index + 1
            };
        } else if word.starts_with('-') || verb {
            index += 1;
        } else {
            break;
        }
    }
    if matches!(name, "env" | "cross-env") {
        while let Some(Element::Word(word)) = elements.get(index) {
            if !word.contains('=') {
                break;
            }
            index = if shell_quoted {
                skip_quoted_tail(elements, index + 1, word)
            } else {
                index + 1
            };
        }
    }
    if name == "timeout" && is_timeout_duration(elements.get(index)) {
        index += 1;
    }
    (index, folder)
}

fn is_program_word(element: Option<&Element>) -> bool {
    matches!(
        element,
        Some(Element::Word(word))
            if !word.contains(['/', '\\']) && (runtime(word).is_some() || is_runner(word))
    )
}
