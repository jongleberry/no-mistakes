use super::builtins::BUILTINS;
use super::order::Runs;
use super::runner_var::{self, ExceptMatch};
use super::under::{findings, is_shell};
use super::words::Words;
use super::{unparsed, Script};
use super::{Hit, Node};
use crate::download_integrity::words::basename;
use crate::launchers::{launcher, Launcher};
use crate::run_command_policy::matcher;
use std::cell::Cell;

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
            return self.variable_path(index, hits);
        }
        // `\name` only stops alias expansion.
        let text = word.text.trim_start_matches('\\');
        let shadowed = functions && self.script.functions.declares(text);
        // Wrapped, any other call is judged as the command pass judges it.
        if shadowed && (!self.under || self.script.functions.defined_at(text, self.node)) {
            if !self.script.functions.defined_at(text, self.node) {
                let reason = "the script defines a function of this name, but not certainly before this call";
                self.unknown(index, reason.into(), hits);
            } else if !self.under {
                self.starts(Runs::Call(text.to_string(), word.line));
            }
            return;
        }
        let wrapper = &self.script.context.wrapper.command;
        if text == wrapper || (text.starts_with('/') && basename(text) == *wrapper) {
            return self.wrapper(index, hits);
        }
        let builtin = in_shell && BUILTINS.contains(&text);
        let name = basename(text);
        if let Some(launcher) = started_by(&name, builtin) {
            self.launched(index, &name, &launcher, in_shell, hits);
        } else if is_shell(&name) {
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
        let words = self.words.named(index);
        let name = matcher::command_name(&words[index]);
        // An entry is one word, so it cannot name a file with a space. One for
        // the wrapper's own name would pass every such call.
        let own = name == self.script.context.wrapper.command;
        let mut except = (!own && !name.contains(char::is_whitespace)).then_some(name);
        let mut reason = reason.map(str::to_string);
        let env = runner_var::uses_runner_var(&self.script.context.wrapper.except)
            .then(|| self.shell_env(index));
        for entry in &self.script.context.wrapper.except {
            let outcome = runner_var::match_except(&words, index, self.words, entry, |var| {
                env.as_ref()
                    .is_some_and(|state| state.runner_var_assigned(var))
            });
            match outcome {
                ExceptMatch::Matched => return,
                ExceptMatch::DynamicSubcommand(token) => {
                    reason = Some(format!(
                        "its subcommand `{token}` is only known at run time, so `except` cannot match it"
                    ));
                    except = None;
                }
                ExceptMatch::NoMatch => {}
            }
        }
        let word = &self.words.words[index];
        self.script.report(word, reason, except, hits);
    }
}

/// How `name` starts another command. `command`, `builtin` and `exec` do that
/// only when Bash itself runs them.
pub(super) fn started_by(name: &str, builtin: bool) -> Option<Launcher> {
    let own = matches!(name, "command" | "builtin" | "exec");
    (builtin || !own).then(|| launcher(name)).flatten()
}
