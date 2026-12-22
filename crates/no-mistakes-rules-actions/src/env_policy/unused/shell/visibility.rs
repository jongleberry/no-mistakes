use super::ScopeScan;
use crate::download_integrity::words::{self, Word};
use std::collections::BTreeSet;

const BUILTINS: &[&str] = &[
    ".",
    ":",
    "[",
    "[[",
    "alias",
    "bg",
    "break",
    "builtin",
    "cd",
    "continue",
    "declare",
    "dirs",
    "disown",
    "echo",
    "enable",
    "eval",
    "exit",
    "export",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "jobs",
    "kill",
    "let",
    "local",
    "logout",
    "mapfile",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readarray",
    "readonly",
    "return",
    "set",
    "shift",
    "shopt",
    "source",
    "test",
    "times",
    "trap",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
    "true",
    "false",
    "select",
    "coproc",
];

const KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "case", "esac", "for", "while", "until", "do", "done",
    "in", "function", "{", "}", "!", "time",
];

const BASIC_TOOLS: &[&str] = &[
    "basename", "cat", "chmod", "chown", "cp", "cut", "date", "dirname", "echo", "grep", "head",
    "id", "ln", "ls", "mkdir", "mv", "printf", "pwd", "rm", "rmdir", "sleep", "sort", "tail",
    "touch", "tr", "uname", "uniq", "wc", "whoami",
];

const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ash", "ksh", "mksh"];

const INTERPRETERS: &[&str] = &[
    "node", "ts-node", "tsx", "python", "python3", "ruby", "perl", "deno", "bun",
];

const SCRIPT_EXTENSIONS: &[&str] = &[
    ".sh", ".bash", ".zsh", ".js", ".mjs", ".cjs", ".ts", ".mts", ".cts", ".py", ".rb", ".pl",
];

pub(super) fn collect_functions(script: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in script.lines() {
        let trimmed = line.trim_start();
        let body = trimmed.strip_prefix("function ").unwrap_or(trimmed);
        if let Some(open) = body.find('(') {
            let name: String = body[..open]
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            let rest = body[open..].trim_start_matches('(');
            if !name.is_empty()
                && name.len() == body[..open].trim_end().len()
                && rest.starts_with(')')
            {
                names.insert(name);
            }
        }
    }
    names
}

fn unseen(name: &str, scan: &mut ScopeScan) {
    scan.hide(format!(
        "runs `{name}`, which may read environment variables outside visible code"
    ));
}

fn literal(text: &str) -> bool {
    !text.contains('$') && !text.contains('`') && !text.contains("${{")
}

fn script_like(text: &str) -> bool {
    text.contains('/') || SCRIPT_EXTENSIONS.iter().any(|ext| text.ends_with(ext))
}

pub(super) fn scan_visibility(
    command: &words::Command,
    scan: &mut ScopeScan,
    functions: &BTreeSet<String>,
) {
    let Some((name, at)) = words::command_at(&command.words) else {
        return;
    };
    if !literal(&name) {
        scan.hide("uses a dynamic command name, so environment readers cannot be proven absent");
        return;
    }
    if functions.contains(&name)
        || KEYWORDS.contains(&name.as_str())
        || BUILTINS.contains(&name.as_str())
    {
        return scan_shell_builtin(&name, command, at, scan);
    }
    if BASIC_TOOLS.contains(&name.as_str()) {
        return;
    }
    let args = &command.words[at + 1..];
    if SHELLS.contains(&name.as_str()) {
        return scan_shell_visibility(&name, args, scan);
    }
    if INTERPRETERS.contains(&name.as_str()) {
        return scan_interpreter_visibility(&name, args, scan);
    }
    let raw = &command.words[at].text;
    if script_like(raw) || script_like(&name) {
        return;
    }
    unseen(&name, scan);
}

fn scan_shell_builtin(name: &str, command: &words::Command, at: usize, scan: &mut ScopeScan) {
    if !matches!(name, "." | "source") {
        return;
    }
    let Some(operand) = command.words.get(at + 1) else {
        scan.hide("sources a script without a literal operand, so environment readers cannot be proven absent");
        return;
    };
    if !literal(&operand.text) {
        scan.hide("sources a dynamic script, so environment readers cannot be proven absent");
    }
}

fn first_operand(args: &[Word]) -> Option<&Word> {
    args.iter().find(|word| !word.text.starts_with('-'))
}

fn scan_shell_visibility(name: &str, args: &[Word], scan: &mut ScopeScan) {
    let has_c = args.iter().any(|word| {
        word.text == "-c"
            || word
                .text
                .strip_prefix('-')
                .filter(|body| !body.starts_with('-'))
                .is_some_and(|body| body.contains('c'))
    });
    if has_c {
        return;
    }
    match first_operand(args) {
        Some(word) if literal(&word.text) => {}
        _ => unseen(name, scan),
    }
}

fn scan_interpreter_visibility(name: &str, args: &[Word], scan: &mut ScopeScan) {
    match first_operand(args) {
        Some(word) if literal(&word.text) && script_like(&word.text) => {}
        _ => unseen(name, scan),
    }
}
