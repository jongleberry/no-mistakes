//! Here-document bodies: they are not commands, but an unquoted one runs its
//! command substitutions.

use super::Scan;
use crate::command_lex::heredoc::{self as shell_heredoc, CarriageReturn};
use crate::download_integrity::words::{expansion::take_expansion, HeredocBody, Range};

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

    /// Record `$(...)` and backtick bodies. Quote characters are literal here
    /// and a backslash keeps the next character literal. Each substitution runs
    /// where the here-document operator is, so it takes that offset.
    fn heredoc_substitutions(&mut self, range: Range<usize>, operator: usize) {
        let chars = &self.chars[..range.end];
        let (mut index, mut line) = (range.start, self.line);
        while index < chars.len() {
            match (chars[index], chars.get(index + 1)) {
                ('\n', _) => line += 1,
                ('\\', Some(&next)) => {
                    line += usize::from(next == '\n');
                    index += 1;
                }
                ('`', _) => {
                    let Some(length) = chars[index + 1..].iter().position(|ch| *ch == '`') else {
                        self.unread_heredoc_substitution.get_or_insert(line);
                        return;
                    };
                    let body: String = chars[index + 1..index + 1 + length].iter().collect();
                    let newlines = body.matches('\n').count();
                    self.substitutions.push((line, operator, body));
                    line += newlines;
                    index += length + 1;
                }
                // `$((` is arithmetic; a substitution inside it is found next.
                ('$', Some('(')) if chars.get(index + 2) != Some(&'(') => {
                    let first = line;
                    let mut word = String::new();
                    let (next, terminated) = take_expansion(chars, index, &mut word, &mut line);
                    if !terminated {
                        self.unread_heredoc_substitution.get_or_insert(first);
                        return;
                    }
                    let body = chars[index + 2..next - 1].iter().collect();
                    self.substitutions.push((first, operator, body));
                    index = next;
                    continue;
                }
                _ => {}
            }
            index += 1;
        }
    }
}
