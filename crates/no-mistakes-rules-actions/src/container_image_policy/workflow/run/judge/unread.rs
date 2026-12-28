//! Report nested shell text the parser cannot safely interpret.

use super::{lines::LineIndex, unanalyzable, ScanContext};
use crate::shell_commands::{Command, Script};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashSet;

pub(super) struct ExpandedScripts {
    parents: FxHashSet<usize>,
}

impl ExpandedScripts {
    pub(super) fn new(script: &Script) -> Self {
        Self {
            parents: script
                .unread_shell
                .iter()
                .filter_map(|unread| unread.parent)
                .collect(),
        }
    }

    /// Whether this command was read from a script expanded before its shell started.
    pub(super) fn contains(&self, commands: &[Command], command: &Command) -> bool {
        let mut parent = command.parent;
        while let Some(index) = parent {
            if self.parents.contains(&index) {
                return true;
            }
            parent = commands.get(index).and_then(|parent| parent.parent);
        }
        false
    }
}

pub(super) fn report(
    context: &ScanContext<'_>,
    script: &Script,
    line_index: &LineIndex<'_>,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    let mut complete = true;
    for unread in &script.unread {
        if unread.value.text.contains("docker") {
            let offset = unread.value.offset(0);
            unanalyzable(
                context,
                line_index,
                offset,
                "command",
                "a nested shell command cannot be read; cannot verify Docker image references.",
                diagnostics,
            );
            complete = false;
        }
    }
    for unread in &script.unread_shell {
        let offset = unread.value.offset(0);
        unanalyzable(
            context,
            line_index,
            offset,
            "command",
            "a nested shell script is expanded by its caller before execution; cannot verify Docker image references.",
            diagnostics,
        );
        complete = false;
    }
    complete
}
