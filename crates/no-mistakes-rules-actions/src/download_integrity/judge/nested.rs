//! Descending into a substitution or a literal `-c` script.

use super::super::url;
use super::super::words::{self, Command, Word};
use super::{Hit, Scope, SkipAnnotationScope, Walk};
use crate::shell_options::command_script;

const MAX_NESTED_DEPTH: usize = 4;

impl Walk<'_> {
    /// `$(...)`, backticks, `<(...)` or `>(...)`, starting on `line`. A subshell
    /// inherits the whole of the enclosing shell. The shell ignores the status
    /// of a process substitution, listed by `processes` as body offsets.
    pub(super) fn substitution(
        &mut self,
        (line, start, body): (usize, usize, String),
        processes: &[usize],
        scope: Scope<'_, '_>,
    ) {
        let scope = Scope {
            line_offset: scope.line_offset + line - 1,
            ..scope
        };
        if processes.contains(&start) {
            self.nest_apart(&body, scope);
        } else {
            self.nest(&body, scope);
        }
    }

    /// Read a body whose check clears only its own downloads.
    fn nest_apart(&mut self, body: &str, scope: Scope<'_, '_>) {
        let first = self.hits.len();
        let exempt = std::mem::take(&mut self.exempt);
        let pending = std::mem::replace(&mut self.pending_start, usize::MAX);
        self.nest(body, scope);
        if std::mem::replace(&mut self.exempt, exempt) {
            self.clear_from(first);
        }
        if self.pending_start == usize::MAX {
            self.pending_start = pending;
        }
    }

    /// A check covers every download from `first` on. They stay in the list, so
    /// the positions that skip comments are applied from do not move.
    pub(super) fn clear_from(&mut self, first: usize) {
        for hit in self.hits.iter_mut().skip(first) {
            hit.dropped = true;
        }
    }

    /// The literal `-c` script of a shell. It inherits the exported step `env`
    /// and no unexported variable. A script the outer shell expands first is not
    /// known, and only its substitutions are read.
    pub(super) fn shell_script(&mut self, command: &Command, scope: Scope<'_, '_>) {
        if !self.dialect.reads_substitutions() {
            return;
        }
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
            &script.operand.script(),
            Scope {
                line_offset: scope.line_offset + script.operand.line - 1,
                partial: None,
                ..scope
            },
        );
    }

    fn nest(&mut self, body: &str, scope: Scope<'_, '_>) {
        if self.skip_scope == Some(SkipAnnotationScope::Step) && url::has_skip(body) {
            self.step_skipped = true;
        } else if scope.depth < MAX_NESTED_DEPTH {
            self.script(
                body,
                Scope {
                    depth: scope.depth + 1,
                    ..scope
                },
            );
        } else if names_downloader(body, self.helpers) {
            self.open_window();
            self.hits.push(Hit {
                url: body.lines().next().unwrap_or_default().trim().to_owned(),
                line: scope.line_offset + 1,
                command: String::new(),
                unanalyzable: true,
                indirect_command: false,
                uncertain_stdout: false,
                too_deep: true,
                dropped: false,
            });
            // A later check says nothing about commands that were not read.
            self.pending_start = self.hits.len();
        }
    }
}

/// Whether text that is not read has a `curl`, `wget` or helper word in it.
fn names_downloader(body: &str, helpers: &[String]) -> bool {
    body.split(|ch: char| ch.is_whitespace() || ";&|()<>$\"'`{}=/\\".contains(ch))
        .any(|word| words::is_downloader(word, helpers))
}

/// Whether the shell expands anything in this word before passing it on.
fn is_expanded(word: &Word) -> bool {
    word.expansion_may_split
        || word.quoted_expansion.is_some()
        || word.bare_expansion.is_some()
        || !word.parameter_expansions.is_empty()
}
