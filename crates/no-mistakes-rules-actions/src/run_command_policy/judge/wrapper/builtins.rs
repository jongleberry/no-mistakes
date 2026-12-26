//! Builtins that run text of their own.

use super::order::Runs;
use super::resolve::Run;
use super::{scan_at, Context, Hit, MAX_NESTED_DEPTH};
use crate::run_command_policy::judge::scan_nested;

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

impl Run<'_, '_> {
    /// Builtins are quiet, except the ones that run text this pass must read.
    pub(super) fn builtin(&self, index: usize, name: &str, hits: &mut Vec<Hit>) {
        let args = (index + 1)..self.words.words.len();
        match name {
            // Wrapped, these are judged with every other command of the shell.
            "eval" if !self.under => {
                self.excusable(index, "`eval` runs text that cannot be checked", hits);
            }
            "source" | "." if !self.under => self.excusable(
                index,
                "the commands in the sourced file are not checked",
                hits,
            ),
            "mapfile" | "readarray" | "compgen" | "complete"
                if args.clone().any(|arg| {
                    self.words
                        .text(arg)
                        .is_some_and(|text| text.starts_with("-C"))
                }) =>
            {
                self.excusable(index, "its `-C` command cannot be checked", hits);
            }
            "trap" => self.trap(index, hits),
            _ => {}
        }
    }

    /// `trap 'action' SIGNAL` runs later, wrapped only if its shell is.
    fn trap(&self, index: usize, hits: &mut Vec<Hit>) {
        let traps = &self.script.context.shell.traps;
        traps.set(traps.get() + 1);
        let mut action = index + 1;
        while matches!(self.words.text(action), Some("--")) {
            action += 1;
        }
        // `trap -p`, `trap - INT` and `trap SIGNAL` register nothing.
        if action + 1 >= self.words.words.len()
            || self
                .words
                .text(action)
                .is_some_and(|text| text.starts_with('-'))
        {
            return;
        }
        let script = self.words.value(action);
        let Some(script) = script.filter(|_| self.script.depth < MAX_NESTED_DEPTH) else {
            self.excusable(index, "its action cannot be read", hits);
            return;
        };
        let mut env = self.script.env_before(self.script.text.len());
        env.mark_assigned(&self.script.assigned_runner_vars);
        let line = self.words.words[action].line - 1;
        let depth = self.script.depth + 1;
        // The command pass does not read an action, so it reads this one here.
        if self.under {
            scan_nested(
                script,
                self.script.context.compiled,
                line,
                depth,
                &env,
                hits,
            );
        }
        // The action runs later, so a function defined further down is there.
        let runs = scan_at(
            script,
            Context {
                under: self.under,
                // The command pass reads no action; wrapped, it is read above.
                read: self.under,
                env,
                ..self.script.context.clone()
            },
            self.script.functions.always(),
            line,
            depth,
            hits,
        );
        self.starts(Runs::Trap {
            exit: self.at_exit(action + 1),
            action: Box::new(runs),
        });
    }

    /// Whether `EXIT` is among the signals from this word on.
    fn at_exit(&self, first: usize) -> bool {
        (first..self.words.words.len())
            .any(|index| matches!(self.words.text(index), Some("EXIT" | "0")))
    }
}
