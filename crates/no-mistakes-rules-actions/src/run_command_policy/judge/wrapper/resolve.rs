use super::launchers::launcher;
use super::under::findings;
use super::words::Words;
use super::{unparsed, Script};
use super::{Hit, Node};
use crate::download_integrity::words::basename;
use crate::run_command_policy::matcher::{self, MatchOutcome};
use std::cell::Cell;

/// What Bash runs itself. A wrapper cannot start one of these.
pub(super) const BUILTINS: &[&str] = &[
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

#[derive(Clone, Copy)]
pub(super) struct Run<'a, 's> {
    pub(super) script: &'a Script<'s>,
    pub(super) node: Node<'a>,
    pub(super) words: &'a Words,
    /// The wrapper started the command being read.
    pub(super) under: bool,
    /// This command names the wrapper as something it starts.
    pub(super) wrapped: &'a Cell<bool>,
}

pub(super) fn command(script: &Script<'_>, node: Node<'_>, hits: &mut Vec<Hit>) {
    let words = Words::of(node, script.text, script.line_offset);
    let wrapped = Cell::new(false);
    let under = script.context.under;
    let run = Run {
        script,
        node,
        words: &words,
        under,
        wrapped: &wrapped,
    };
    let keyword = run
        .words
        .words
        .first()
        .filter(|word| KEYWORDS.contains(&word.text.as_str()));
    match keyword {
        Some(word) if !script.has_error => hits.push(unparsed(word.line)),
        Some(_) => {}
        None => {
            let before = findings(hits);
            run.at(0, true, true, hits);
            if wrapped.get() && findings(hits) > before {
                run.replace();
            }
        }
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
        if self.words.dynamic[index] && self.under {
            return self.judge(index, hits);
        } else if self.words.dynamic[index] {
            let reason = "the command name is only known at run time";
            return self.script.report(word, Some(reason.into()), hits);
        }
        // `\name` only stops alias expansion.
        let text = word.text.trim_start_matches('\\');
        let shadowed = functions && self.script.functions.declares(text);
        // Wrapped, any other call is judged as the command pass judges it.
        if shadowed && (!self.under || self.script.functions.defined_at(text, self.node)) {
            if !self.script.functions.defined_at(text, self.node) {
                let reason = "the script defines a function of this name, but not certainly before this call";
                self.unknown(index, reason.into(), hits);
            }
            return;
        }
        let wrapper = &self.script.context.wrapper.command;
        if text == wrapper || (text.starts_with('/') && basename(text) == *wrapper) {
            return self.wrapper(index, hits);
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

    /// Text this command runs that cannot be read: a diagnostic when wrapped,
    /// else a finding unless `except` names the command.
    pub(super) fn excusable(&self, index: usize, reason: &str, hits: &mut Vec<Hit>) {
        if self.under {
            return self.unknown(index, reason.into(), hits);
        }
        self.external(index, Some(reason), hits);
    }

    /// Judge it by `commands` when wrapped; else report it unless in `except`.
    pub(super) fn external(&self, index: usize, reason: Option<&str>, hits: &mut Vec<Hit>) {
        if self.under {
            return self.judge(index, hits);
        }
        let mut reason = reason.map(str::to_string);
        for except in &self.script.context.wrapper.except {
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
