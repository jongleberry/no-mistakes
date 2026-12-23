//! The `commands` entries, applied to a command read from the grammar.

use super::resolve::Run;
use super::under::findings;
use super::{Hit, Script};
use crate::download_integrity::words::{self, basename};
use crate::run_command_policy::judge::{abstain, check_command, env, EnvState};

impl Script<'_> {
    /// The environment of a command at byte `at`, as the command pass tracks it.
    pub(super) fn env_before(&self, at: usize) -> EnvState {
        let compiled = self.context.compiled;
        let mut state = self.context.env.clone();
        let parsed = words::parse_with_quoted_variadics(&self.text[..at]);
        let changes = parsed.commands.iter().any(|command| {
            words::command_at(&command.words).is_some_and(|(name, at)| {
                env::shell_env_may_change(&name, &command.words, at, compiled)
            })
        });
        if changes {
            state.mark_mutated();
        }
        state
    }
}

impl Run<'_, '_> {
    /// The environment a shell started at word `index` begins with.
    pub(super) fn shell_env(&self, index: usize) -> EnvState {
        let at = self.words.prefix + index;
        let env = self.script.env_before(self.node.start_byte());
        env.with_assignments(&self.words.lexed, at)
    }

    /// Apply the `commands` entries to the command at word `index`.
    pub(super) fn judge(&self, index: usize, hits: &mut Vec<Hit>) {
        self.judge_lexed(self.words.prefix + index, hits);
    }

    fn judge_lexed(&self, at: usize, hits: &mut Vec<Hit>) {
        let compiled = self.script.context.compiled;
        let words = &self.words.lexed;
        let word = &words[at];
        let name = basename(&word.text);
        let dynamic = self.words.command_dynamic;
        if !abstain::command(&name, word, dynamic, word.line, compiled, hits) {
            let env = self.script.env_before(self.node.start_byte());
            check_command(words, at, dynamic, 0, compiled, &env, hits);
        }
    }

    /// The command pass judged one command here: the one that starts the
    /// wrapper, or the wrapper itself. The finding under the wrapper replaces
    /// whatever it found, so one command gives one finding.
    pub(super) fn replace(&self) {
        if let Some((_, at)) = words::command_at(&self.words.lexed) {
            let mut hits = Vec::new();
            self.judge_lexed(at, &mut hits);
            hits.retain(|hit| findings(std::slice::from_ref(hit)) > 0);
            self.script.context.replaced.borrow_mut().append(&mut hits);
        }
    }
}
