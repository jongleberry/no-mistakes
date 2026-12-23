use super::launchers::launcher;
use super::words::Words;
use super::{unparsed, Script};
use super::{Hit, Node};
use crate::download_integrity::words::basename;
use crate::run_command_policy::matcher::{self, MatchOutcome};

/// What Bash runs itself. A wrapper cannot start one of these.
const BUILTINS: &[&str] = &[
    ".",
    ":",
    "[",
    "alias",
    "bg",
    "bind",
    "break",
    "builtin",
    "caller",
    "cd",
    "command",
    "compgen",
    "complete",
    "compopt",
    "continue",
    "declare",
    "dirs",
    "disown",
    "echo",
    "enable",
    "eval",
    "exec",
    "exit",
    "export",
    "false",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "history",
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
    "suspend",
    "test",
    "times",
    "trap",
    "true",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
];

/// Words that are never a command. The grammar reads one as a command name only
/// when it misread the script.
const KEYWORDS: &[&str] = &[
    "!", "{", "}", "[[", "]]", "if", "then", "elif", "else", "fi", "case", "esac", "for", "select",
    "while", "until", "do", "done", "function", "in",
];

pub(super) struct Run<'a, 's> {
    pub(super) script: &'a Script<'s>,
    pub(super) node: Node<'a>,
    pub(super) words: Words,
}

pub(super) fn command(script: &Script<'_>, node: Node<'_>, source: &str, hits: &mut Vec<Hit>) {
    let run = Run {
        script,
        node,
        words: Words::of(node, source, script.line_offset),
    };
    let keyword = run
        .words
        .words
        .first()
        .filter(|word| KEYWORDS.contains(&word.text.as_str()));
    match keyword {
        Some(word) if !script.has_error => hits.push(unparsed(word.line)),
        Some(_) => {}
        None => run.at(0, true, true, hits),
    }
}

impl Run<'_, '_> {
    /// Judge the command that starts at word `index`. `in_shell` means Bash
    /// itself runs it, so builtins apply; `functions` means a function of
    /// that name would run.
    pub(super) fn at(&self, index: usize, in_shell: bool, functions: bool, hits: &mut Vec<Hit>) {
        let Some(word) = self.words.words.get(index) else {
            return;
        };
        if self.words.dynamic[index] {
            let reason = "the command name is only known at run time";
            self.script.report(word, Some(reason.into()), hits);
            return;
        }
        // `\name` only stops alias expansion.
        let text = word.text.trim_start_matches('\\');
        let shadowed = functions && self.script.functions.declares(text);
        if shadowed {
            if !self.script.functions.defined_at(text, self.node) {
                let reason = "the script defines a function of this name, but not certainly before this call";
                self.script.report(word, Some(reason.into()), hits);
            }
            return;
        }
        let wrapper = &self.script.wrapper.command;
        if text == wrapper || (text.starts_with('/') && basename(text) == *wrapper) {
            return;
        }
        let builtin = in_shell && BUILTINS.contains(&text);
        let name = basename(text);
        // `command`, `builtin`, `exec` and bare `time` are Bash's own only
        // when Bash runs them.
        let launches = match name.as_str() {
            "command" | "builtin" | "exec" => builtin,
            _ => true,
        };
        if let Some(launcher) = launches.then(|| launcher(&name)).flatten() {
            self.launched(index, &name, &launcher, in_shell, hits);
        } else if matches!(name.as_str(), "bash" | "sh" | "zsh" | "dash" | "ksh") {
            self.shell(index, &name, hits);
        } else if builtin {
            self.builtin(index, text, hits);
        } else {
            self.external(index, None, hits);
        }
    }

    pub(super) fn excusable(&self, index: usize, reason: &str, hits: &mut Vec<Hit>) {
        self.external(index, Some(reason), hits);
    }

    /// Report the command at `index` unless `except` names it.
    pub(super) fn external(&self, index: usize, reason: Option<&str>, hits: &mut Vec<Hit>) {
        let mut reason = reason.map(str::to_string);
        for except in &self.script.wrapper.except {
            let words = &self.words.words;
            let dynamic = self.words.dynamic[index];
            match matcher::match_command(words, index, dynamic, except) {
                MatchOutcome::Matched(_) => return,
                MatchOutcome::DynamicSubcommand { token, .. } => {
                    reason = Some(format!(
                        "its subcommand `{token}` is only known at run time, so `except` cannot match it"
                    ));
                }
                MatchOutcome::NoMatch => {}
            }
        }
        self.script.report(&self.words.words[index], reason, hits);
    }
}
