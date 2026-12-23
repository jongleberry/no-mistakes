//! Descending into a substitution or a literal `-c` script.

use super::super::url;
use super::super::words::{self, Command, Word};
use super::{Hit, Scope, SkipAnnotationScope, Walk};
use crate::shell_options::command_script;

const MAX_NESTED_DEPTH: usize = 4;

impl Walk<'_> {
    /// `$(...)`, backticks, `<(...)` or `>(...)`, starting on `line`. A subshell
    /// inherits the whole of the enclosing shell.
    pub(super) fn substitution(&mut self, body: &str, line: usize, scope: Scope<'_, '_>) {
        self.nest(
            body,
            Scope {
                line_offset: scope.line_offset + line - 1,
                ..scope
            },
        );
    }

    /// The literal `-c` script of a shell. It inherits the exported step `env`
    /// and no unexported variable. A script the outer shell expands first is not
    /// known, and only its substitutions are read.
    pub(super) fn shell_script(&mut self, command: &Command, scope: Scope<'_, '_>) {
        let Some((name, at)) = words::command_at(&command.words) else {
            return;
        };
        let Some(script) = command_script(&name, &command.words, at) else {
            return;
        };
        if is_expanded(script.operand) {
            return;
        }
        self.nest(
            &script.operand.text,
            Scope {
                line_offset: scope.line_offset + script.operand.line - 1,
                partial: None,
                ..scope
            },
        );
    }

    fn nest(&mut self, body: &str, scope: Scope<'_, '_>) {
        if self.skip_scope == Some(SkipAnnotationScope::Step) && url::has_skip(body) {
            self.exempt = true;
        } else if scope.depth < MAX_NESTED_DEPTH {
            self.script(
                body,
                Scope {
                    depth: scope.depth + 1,
                    ..scope
                },
            );
        } else {
            self.open_window();
            self.hits.push(Hit {
                url: body.lines().next().unwrap_or_default().trim().to_owned(),
                line: scope.line_offset + 1,
                command: String::new(),
                unanalyzable: true,
                indirect_command: false,
                too_deep: true,
                skipped: false,
            });
            // A later check says nothing about commands that were not read.
            self.pending_start = self.hits.len();
        }
    }
}

/// Whether the shell expands anything in this word before passing it on.
fn is_expanded(word: &Word) -> bool {
    word.expansion_may_split
        || word.quoted_expansion.is_some()
        || word.bare_expansion.is_some()
        || !word.parameter_expansions.is_empty()
}
