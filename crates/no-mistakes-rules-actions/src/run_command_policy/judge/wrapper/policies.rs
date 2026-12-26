//! The `commands` entries under the wrapper. A command the command pass does
//! not read there is judged by the command pass's own routine, never by a copy.

use super::resolve::Run;
use super::under::is_diagnostic;
use super::{Hit, Script};
use crate::download_integrity::words::{self, Word};
use crate::run_command_policy::judge::{env, judge_command, script_operand, EnvState, Scan};

impl Script<'_> {
    /// The environment of a command at byte `at`, as the command pass tracks it.
    pub(super) fn env_before(&self, at: usize) -> EnvState {
        let mut state = self.context.env.clone();
        let first = *self.first_change.get_or_init(|| self.first_change());
        if first.is_some_and(|change| change < self.text[..at].chars().count()) {
            state.mark_mutated();
        }
        state
    }

    /// Where the environment may first change, in characters.
    fn first_change(&self) -> Option<usize> {
        let compiled = self.context.compiled;
        // Without `requireEnv` the text is not lexed at all.
        if compiled
            .commands
            .iter()
            .all(|item| item.require_env.is_empty())
        {
            return None;
        }
        let literal = self.context.env.literal_backslash();
        let parsed = if literal {
            words::parse_variadics_step(self.text, true)
        } else {
            words::parse_bourne_variadics(self.text)
        };
        env::first_change(&parsed.commands, compiled).map(|first| parsed.commands[first].anchor)
    }
}

impl Run<'_, '_> {
    /// The environment a shell started at word `index` begins with.
    pub(super) fn shell_env(&self, index: usize) -> EnvState {
        let at = self.words.prefix + index;
        let mut env = self.script.env_before(self.node.start_byte());
        env.mark_assigned(&self.script.assigned_runner_vars);
        env.with_assignments(&self.words.lexed, at)
    }

    /// Whether the command pass reads the `-c` script of the shell at `index`.
    pub(super) fn reads_script(&self, name: &str, index: usize) -> bool {
        let at = self.words.prefix + index;
        script_operand(name, &self.words.lexed, at).is_some()
    }

    /// The word the command pass judges for this command.
    fn read_at(&self, from: usize) -> Option<(String, usize)> {
        let words: &[Word] = &self.words.lexed[from..];
        words::command_at(words).map(|(name, at)| (name, from + at))
    }

    /// What the command pass would find if it read the command from `index`.
    pub(super) fn command_hits(&self, index: usize) -> Vec<Hit> {
        let mut hits = Vec::new();
        if let Some((name, at)) = self.read_at(self.words.prefix + index) {
            self.judge_word(&name, at, &mut hits);
        }
        hits
    }

    fn judge_word(&self, name: &str, at: usize, hits: &mut Vec<Hit>) {
        let env = self.script.env_before(self.node.start_byte());
        let scan = Scan {
            compiled: self.script.context.compiled,
            env: &env,
            line_offset: 0,
            depth: self.script.depth,
        };
        let dynamic = self.words.command_dynamic;
        judge_command(name, &self.words.lexed, at, dynamic, &scan, hits);
    }

    /// Apply the `commands` entries to the command started at word `index`,
    /// unless the command pass already judged it where it reads this command.
    pub(super) fn judge(&self, index: usize, hits: &mut Vec<Hit>) {
        let started = self.read_at(self.words.prefix + index).map(|item| item.1);
        if !self.script.context.read || started != self.read_at(0).map(|item| item.1) {
            hits.extend(self.command_hits(index));
        }
    }

    /// Whether the command pass's routine reads the `-c` script of the shell
    /// at `index`. Under the wrapper it always is, here or in `shell`.
    pub(super) fn script_is_read(&self, name: &str, index: usize) -> bool {
        let at = self.words.prefix + index;
        self.under
            || (self.script.context.read
                && self.reads_script(name, index)
                && self.read_at(0).is_some_and(|item| item.1 == at))
    }

    /// The command pass judged one command here: the one that starts the
    /// wrapper, or the wrapper itself. The finding under the wrapper replaces
    /// what it found, so one command gives one finding. Its diagnostics stay.
    pub(super) fn replace(&self) {
        let read = self.script.context.read;
        if let Some((name, at)) = self.read_at(0).filter(|_| read) {
            let mut hits = Vec::new();
            // `at` indexes `lexed`, and is inside the assignments for one the
            // lexer does not know, such as `FOO+=x`.
            if script_operand(&name, &self.words.lexed, at).is_none() {
                self.judge_word(&name, at, &mut hits);
            }
            hits.retain(|hit| !is_diagnostic(hit));
            self.script.context.replaced.borrow_mut().append(&mut hits);
        }
    }
}
