//! Whether a body runs an `EXECUTE` whose text may be another one than the text that was read.
//! The reader keeps one value for a variable: the one that is written last.
use super::bindings::variable_key;
use super::execution::branch_header_end;
use super::{Token, TokenWithSpan};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Open {
    /// Each block, loop and branch has a number of its own.
    id: usize,
    repeats: bool,
}

struct Write {
    within: Vec<Open>,
    read: bool,
}

#[derive(Default)]
pub(super) struct Executes {
    open: Vec<Open>,
    next: usize,
    written: HashMap<String, Write>,
    /// Variables that a loop runs with a value from before the loop.
    from_before: Vec<(String, Vec<Open>)>,
    unread: bool,
}

impl Executes {
    pub(super) fn any_unread(&self) -> bool {
        self.unread
    }

    /// Follows the control words of a statement, and returns the action after them.
    pub(super) fn action<'a>(&mut self, code: &'a [&'a TokenWithSpan]) -> &'a [&'a TokenWithSpan] {
        let mut at = 0;
        while let Some(token) = code.get(at) {
            let header = branch_header_end(code, at).map(|end| end + 1);
            let next = if matches!(token.token, Token::ShiftLeft) {
                Some(at + 3)
            } else if is(token, &["END"]) {
                self.open.pop();
                None
            } else if is(token, &["DECLARE"]) {
                Some(at + 1)
            } else if is(token, &["BEGIN", "LOOP"]) {
                self.enter(is(token, &["LOOP"]));
                Some(at + 1)
            } else if is(token, &["IF"]) {
                self.enter(false);
                header
            } else if is(token, &["FOR", "FOREACH", "WHILE"]) {
                self.enter(true);
                self.write(code.get(at + 1).copied().and_then(variable_key), false);
                header
            } else if is(token, &["CASE"]) {
                self.enter(false);
                let when = code[at..].iter().position(|token| is(token, &["WHEN"]));
                when.map(|offset| at + offset)
            } else if is(token, &["ELSE", "EXCEPTION"]) {
                self.turn();
                Some(at + 1)
            } else if is(token, &["ELSIF", "ELSEIF", "WHEN"]) {
                self.turn();
                header
            } else {
                break;
            };
            let Some(next) = next else {
                return &[];
            };
            at = next;
        }
        let action = code.get(at..).unwrap_or_default();
        self.write_targets(action);
        action
    }

    /// An `EXECUTE` of a variable, or of an expression that has no name.
    pub(super) fn execute(&mut self, variable: Option<String>, read: bool) {
        let Some(name) = variable else {
            self.unread |= !read;
            return;
        };
        let certain = self.written.get(&name).filter(|write| {
            // A write in a branch that is closed by now may not have run.
            read && write.read && self.open.starts_with(&write.within)
        });
        match certain {
            Some(write) => {
                let since = &self.open[write.within.len()..];
                let loops: Vec<_> = since.iter().copied().filter(|it| it.repeats).collect();
                self.from_before.push((name, loops));
            }
            None => self.unread = true,
        }
    }

    pub(super) fn write(&mut self, name: Option<String>, read: bool) {
        let Some(name) = name else {
            return;
        };
        // The next round of the loop runs this value.
        self.unread |= self
            .from_before
            .iter()
            .any(|(ran, loops)| *ran == name && loops.iter().any(|it| self.open.contains(it)));
        let within = self.open.clone();
        self.written.insert(name, Write { within, read });
    }

    /// `SELECT ... INTO a, b` writes values that nobody can read.
    fn write_targets(&mut self, action: &[&TokenWithSpan]) {
        let Some(into) = action.iter().position(|token| is(token, &["INTO"])) else {
            return;
        };
        let targets = action[into + 1..].iter();
        let targets = targets.skip_while(|token| is(token, &["STRICT"]));
        for pair in targets.collect::<Vec<_>>().chunks(2) {
            self.write(variable_key(pair[0]), false);
            if !matches!(pair.get(1).map(|token| &token.token), Some(Token::Comma)) {
                break;
            }
        }
    }

    fn enter(&mut self, repeats: bool) {
        self.next += 1;
        self.open.push(Open {
            id: self.next,
            repeats,
        });
    }

    /// Another branch of the same statement.
    fn turn(&mut self) {
        self.open.pop();
        self.enter(false);
    }
}

fn is(token: &TokenWithSpan, words: &[&str]) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none()
        && words.iter().any(|expected| word.value.eq_ignore_ascii_case(expected)))
}
