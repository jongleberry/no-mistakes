//! A reader of a shell's options. `run-command-policy` and download integrity
//! call it, so they agree on where a `-c` script is and whether it runs.
//! `docker-build-secrets` reads `-c` with its own `shell_invoke/posix_args.rs`.

use crate::download_integrity::words::Word;

pub(crate) struct CommandScript<'a> {
    pub(crate) operand: &'a Word,
    /// The shell's own entry also judges its options.
    pub(crate) judge_shell: bool,
}

/// The `-c` script of the shell `name` at `words[at]`: the first word after its
/// options, when one of them holds `c`.
pub(crate) fn command_script<'a>(
    name: &str,
    words: &'a [Word],
    at: usize,
) -> Option<CommandScript<'a>> {
    if !matches!(name, "bash" | "sh" | "zsh") {
        return None;
    }
    let read = read(name, at + 1, |index| {
        words.get(index).map(|word| (word.text.as_str(), false))
    });
    let operand = words
        .get(read.operand)
        .filter(|_| read.command && !read.runs_nothing)?;
    Some(CommandScript {
        operand,
        judge_shell: read.judge_shell,
    })
}

/// Bash also takes these with one dash, before its short options.
const LONG: &[&str] = &[
    "debug",
    "debugger",
    "dump-po-strings",
    "dump-strings",
    "help",
    "init-file",
    "login",
    "noediting",
    "noprofile",
    "norc",
    "posix",
    "pretty-print",
    "rcfile",
    "restricted",
    "verbose",
    "version",
];

#[derive(Default)]
pub(crate) struct Invocation<'a> {
    /// The first word after the options and their values.
    pub(crate) operand: usize,
    /// A `-c` cluster or `--command` was read.
    pub(crate) command: bool,
    /// A `-s` cluster was read.
    pub(crate) stdin: bool,
    /// An option begins with `+`, or names its value in a later word in a way
    /// other than a lone `-o`, `-O` or `--rcfile`, as in `-euo pipefail`. The
    /// shell's own entry still judges those options.
    pub(crate) judge_shell: bool,
    /// The shell prints something or stops on a usage error, and runs nothing.
    pub(crate) runs_nothing: bool,
    /// The first long option that is not known.
    pub(crate) unrecognized: Option<&'a str>,
    /// An option only known at run time, where reading stopped.
    pub(crate) dynamic: Option<&'a str>,
}

/// Read the options from word `at` the way the shell does. `word` gives each
/// word's text and whether it is only known at run time.
pub(crate) fn read<'a>(
    name: &str,
    mut at: usize,
    word: impl Fn(usize) -> Option<(&'a str, bool)>,
) -> Invocation<'a> {
    let mut found = Invocation::default();
    let mut short = false;
    while let Some((text, dynamic)) = word(at) {
        if dynamic {
            // A path names a file, and so does a last word. Anything else
            // could be `-c`, with the script after it.
            if !(found.command || text.contains('/') || word(at + 1).is_none()) {
                found.dynamic = Some(text);
            }
            break;
        }
        if matches!(text, "-" | "--") {
            at += 1;
            break;
        }
        if let Some(long) = long_option(name, text, short) {
            found.runs_nothing |= rejects(name, long, short);
            match long {
                "rcfile" => at += 1,
                "init-file" => {
                    at += 1;
                    found.judge_shell = true;
                }
                "dump-po-strings" | "dump-strings" | "help" | "pretty-print" | "version" => {
                    found.runs_nothing = true;
                }
                "command" => {
                    found.command = true;
                    found.unrecognized = found.unrecognized.or(Some(text));
                }
                _ if LONG.contains(&long) => {}
                _ => found.unrecognized = found.unrecognized.or(Some(text)),
            }
        } else if text.len() > 1 && text.starts_with(['-', '+']) {
            short = true;
            let flags = flags(name, text);
            found.command |= text.starts_with('-') && flags.contains('c');
            found.stdin |= text.starts_with('-') && flags.contains('s');
            let values = option_names(name, text);
            let lone = matches!(text, "-o" | "-O");
            found.judge_shell |= text.starts_with('+') || (values > 0 && !lone);
            at += values;
        } else {
            break;
        }
        at += 1;
    }
    found.operand = at;
    found
}

/// The name of a long option: `--name`, or for `bash` and `sh` `-name`.
fn long_option<'a>(name: &str, text: &'a str, short: bool) -> Option<&'a str> {
    text.strip_prefix("--").or_else(|| {
        text.strip_prefix('-')
            .filter(|long| matches!(name, "bash" | "sh") && !short && LONG.contains(long))
    })
}

/// The shell stops with a usage error on this long option: Bash takes long
/// options only before the short ones, and zsh has none of Bash's own.
fn rejects(name: &str, long: &str, short: bool) -> bool {
    match name {
        "zsh" => matches!(
            long,
            "rcfile" | "init-file" | "norc" | "noprofile" | "posix"
        ),
        _ => short,
    }
}

/// The flag letters of a cluster. zsh reads the rest of one after `o` as the
/// option name.
fn flags<'a>(name: &str, cluster: &'a str) -> &'a str {
    match cluster.find('o').filter(|_| name == "zsh") {
        Some(at) => &cluster[..at],
        None => cluster,
    }
}

/// How many of the next words name options for this cluster.
fn option_names(name: &str, cluster: &str) -> usize {
    if name == "zsh" {
        return usize::from(cluster.ends_with('o'));
    }
    cluster.matches(['o', 'O']).count()
}
