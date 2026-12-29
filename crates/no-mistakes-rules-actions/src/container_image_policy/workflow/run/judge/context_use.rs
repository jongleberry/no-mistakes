//! Persistent `docker context use` mutations in execution order.

use super::super::docker;
use crate::shell_commands::{Command, MaskedGitHubExpressions};
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct ContextUse {
    seen: bool,
}

impl ContextUse {
    pub(super) fn before(&self) -> bool {
        self.seen
    }

    pub(super) fn record(&mut self, mutation: bool) {
        self.seen |= mutation;
    }
}

pub(super) fn mutation(
    command: &Command,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
    executable: bool,
    remote: bool,
) -> bool {
    executable && !remote && docker::context_use(command, script, env)
}
