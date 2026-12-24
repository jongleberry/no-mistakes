//! The substitutions of an unquoted here-document body. Quote characters are
//! literal there, and a backslash keeps the next character literal.

use super::expansion::take_expansion;

pub struct Substitution {
    /// Where the text inside it starts, and where reading goes on.
    pub start: usize,
    pub next: usize,
    /// The commands the shell reads. An unclosed backtick has none.
    pub body: String,
    pub closed: bool,
}

/// The first `$(...)` or backtick substitution at or after `index`.
pub fn next_substitution(chars: &[char], mut index: usize) -> Option<Substitution> {
    while index < chars.len() {
        match (chars[index], chars.get(index + 1)) {
            // `$$` is the process ID, so a `(` after it is literal.
            ('\\', _) | ('$', Some('$')) => index += 2,
            ('`', _) => return Some(backticks(chars, index + 1)),
            // `$((` is arithmetic; a substitution inside it is found next.
            ('$', Some('(')) if chars.get(index + 2) != Some(&'(') => {
                let (mut word, mut line) = (String::new(), 0);
                let (next, closed) = take_expansion(chars, index, &mut word, &mut line);
                let start = index + 2;
                let end = next.saturating_sub(1).max(start).min(chars.len());
                return Some(Substitution {
                    start,
                    next,
                    body: chars[start.min(end)..end].iter().collect(),
                    closed,
                });
            }
            _ => index += 1,
        }
    }
    None
}

/// An escaped backtick does not close the substitution: it nests another one,
/// so one level of `` \` ``, `\$` and `\\` is removed from the body.
fn backticks(chars: &[char], start: usize) -> Substitution {
    let mut body = String::new();
    let mut index = start;
    while let Some(&ch) = chars.get(index) {
        match (ch, chars.get(index + 1)) {
            ('`', _) => {
                return Substitution {
                    start,
                    next: index + 1,
                    body,
                    closed: true,
                }
            }
            ('\\', Some(&next @ ('`' | '$' | '\\'))) => {
                body.push(next);
                index += 2;
            }
            _ => {
                body.push(ch);
                index += 1;
            }
        }
    }
    Substitution {
        start,
        next: chars.len(),
        body: String::new(),
        closed: false,
    }
}
