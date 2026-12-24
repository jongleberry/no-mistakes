//! Whether a first line runs Bash or sh.

use no_mistakes_rules_actions::command_lex::words::{split_quoted_words, Whitespace};

/// An absolute interpreter named `bash` or `sh`, or `env` starting one.
pub(super) fn has_bash_shebang_source(header: &str) -> bool {
    let Some(line) = header
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("#!"))
    else {
        return false;
    };
    let line = line.trim();
    let (interpreter, rest) = line
        .split_once(|c: char| c.is_ascii_whitespace())
        .unwrap_or((line, ""));
    if !interpreter.starts_with('/') {
        return false;
    }
    match basename(interpreter) {
        "env" => env_runs_shell(rest),
        name => is_shell(name),
    }
}

fn is_shell(name: &str) -> bool {
    matches!(name, "bash" | "sh")
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The first word after `env`'s options and assignments is the command.
fn env_runs_shell(rest: &str) -> bool {
    let words = split_quoted_words(rest, Whitespace::Ascii).unwrap_or_else(|| {
        rest.split_ascii_whitespace()
            .map(str::to_owned)
            .collect()
    });
    let mut words = words.iter().map(String::as_str);
    while let Some(word) = words.next() {
        let command = if let Some(long) = word.strip_prefix("--") {
            match long {
                "" => words.next(),
                "unset" | "chdir" | "argv0" => {
                    words.next();
                    continue;
                }
                _ => match long.strip_prefix("split-string=") {
                    Some(command) => Some(command),
                    None => continue,
                },
            }
        } else if let Some(cluster) = word.strip_prefix('-') {
            // `-S` holds the command; `-u`, `-C` and `-a` hold a value.
            match cluster.find(['S', 'u', 'C', 'a']) {
                Some(at) if cluster[at..].starts_with('S') => {
                    match &cluster[at + 1..] {
                        "" => continue,
                        attached => Some(attached),
                    }
                }
                Some(at) => {
                    if at + 1 == cluster.len() {
                        words.next();
                    }
                    continue;
                }
                None => continue,
            }
        } else if word.contains('=') {
            continue;
        } else {
            Some(word)
        };
        return command.is_some_and(|command| is_shell(basename(command)));
    }
    false
}
