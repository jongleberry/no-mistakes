//! Here-document bodies: they are not commands, but an unquoted one runs its
//! command substitutions.

use super::Scan;
use crate::command_lex::heredoc::{self as shell_heredoc, CarriageReturn};
use crate::download_integrity::words::{next_substitution, HeredocBody, Range};

impl Scan<'_> {
    pub(super) fn skip_heredocs(&mut self) {
        let start = self.index + 1;
        self.index = start;
        self.line += 1;
        for (opener, quoted, operator) in std::mem::take(&mut self.pending) {
            let body_start = self.index;
            let body = shell_heredoc::skip_body(
                self.chars,
                self.index,
                opener.delimiter.chars(),
                opener.strip_tabs,
                CarriageReturn::BeforeNewline,
            );
            self.index = body.end;
            if !quoted {
                self.heredoc_substitutions(body_start..body.end, operator);
            }
            self.line += body.newlines;
            self.heredoc_bodies.push(HeredocBody {
                range: body_start..body.end,
                quoted,
            });
            if !body.terminated {
                self.unterminated = true;
                self.stop = true;
                break;
            }
        }
        self.heredoc_ranges.push(start..self.index);
        self.current.anchor = self.index;
    }

    /// Record `$(...)` and backtick bodies. Each substitution runs where the
    /// here-document operator is, so it takes that offset.
    fn heredoc_substitutions(&mut self, range: Range<usize>, operator: usize) {
        let chars = &self.chars[..range.end];
        let (mut index, mut seen, mut line) = (range.start, range.start, self.line);
        while let Some(found) = next_substitution(chars, index) {
            line += chars[seen..found.start]
                .iter()
                .filter(|ch| **ch == '\n')
                .count();
            seen = found.start;
            if !found.closed {
                self.unread_heredoc_substitution.get_or_insert(line);
                return;
            }
            // Both kinds take the operator's offset, so tell them apart here.
            if self.chars[found.start - 1] == '`' {
                if self.dialect.reads_backticks() {
                    self.substitutions.push((line, operator, found.body));
                }
            } else {
                self.dollar_body(line, operator, found.body);
            }
            index = found.next;
        }
    }
}
