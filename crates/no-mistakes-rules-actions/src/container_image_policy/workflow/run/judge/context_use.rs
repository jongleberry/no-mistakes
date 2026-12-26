//! Persistent `docker context use` mutations ordered by source position.

use super::super::docker;
use super::certainty::command_start;
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

pub(super) struct ContextUseStates {
    before: Vec<bool>,
    any: bool,
}

impl ContextUseStates {
    pub(super) fn new(commands: &[Command], script: &str, env: &FxHashMap<String, String>) -> Self {
        let mut before = vec![false; commands.len()];
        let mut order: Vec<_> = (0..commands.len()).collect();
        order.sort_by_key(|&index| command_start(&commands[index]));
        let mut seen = false;
        for index in order {
            before[index] = seen;
            seen |= docker::context_use(&commands[index], script, env);
        }
        Self { before, any: seen }
    }

    pub(super) fn before(&self, command_index: usize) -> bool {
        self.before.get(command_index).copied().unwrap_or(true)
    }

    pub(super) fn any(&self) -> bool {
        self.any
    }
}
