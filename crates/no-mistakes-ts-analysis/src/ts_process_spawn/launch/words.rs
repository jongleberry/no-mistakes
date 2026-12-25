//! The words of a command string and the shell operators between them. A
//! `$(…)` or backtick substitution is part of the word it stands in, and its own
//! commands follow the outer ones as a command string of their own.
//!
//! The Bash grammar is not used: it needs the whole script, while text built
//! from a template is only partly authored, and a value put into it is one word,
//! whatever it holds.

use super::Element;

#[derive(Default)]
pub(crate) struct ShellWords {
    elements: Vec<Element>,
    word: String,
    quote: Option<char>,
    escaped: bool,
    /// What closes each substitution, group and quote that is open.
    nest: Vec<char>,
    /// The text of the open substitution, and of the ones that closed.
    body: Body,
    bodies: Vec<Body>,
}

/// A substitution's text in order: `true` for text put into the command, which
/// stays one word when the substitution is read.
type Body = Vec<(bool, String)>;

impl ShellWords {
    pub(crate) fn of(command: &str) -> Vec<Element> {
        let mut words = Self::default();
        words.authored(command);
        words.finish()
    }

    /// Text written in the source, where operators and quotes count.
    pub(crate) fn authored(&mut self, text: &str) {
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            let escaped = std::mem::take(&mut self.escaped);
            if !self.nest.is_empty() {
                self.substituted(ch, escaped);
                continue;
            }
            let opens = !escaped
                && self.quote != Some('\'')
                && (ch == '`' || (ch == '(' && self.word.ends_with('$')));
            if opens {
                self.word.push(ch);
                self.nest.push(if ch == '`' { '`' } else { ')' });
                continue;
            }
            if let Some(quote) = self.quote {
                // A quoted text is still split at whitespace, as words of its own.
                if ch == quote && !escaped {
                    self.quote = None;
                }
                self.escaped = ch == '\\' && quote == '"' && !escaped;
                match ch.is_whitespace() {
                    true => self.end_word(),
                    false => self.word.push(ch),
                }
                continue;
            }
            // A backslash at the end of a line continues it.
            if escaped && ch == '\n' {
                self.word.pop();
                self.end_word();
                continue;
            }
            let redirect = self.word.ends_with(['>', '<']);
            let operator = !escaped
                && match ch {
                    ';' | '\n' => true,
                    '|' => !redirect,
                    '&' => !redirect && chars.peek() != Some(&'>'),
                    _ => false,
                };
            if operator {
                self.end_word();
                // Nothing ran before it, so no command ends here.
                if !self.elements.is_empty() {
                    self.elements.push(Element::Operator);
                }
            } else if ch.is_whitespace() {
                self.end_word();
            } else {
                self.escaped = ch == '\\' && !escaped;
                if matches!(ch, '"' | '\'') && !escaped {
                    self.quote = Some(ch);
                }
                self.word.push(ch);
            }
        }
    }

    /// One character inside a substitution, where nothing ends the word.
    fn substituted(&mut self, ch: char, escaped: bool) {
        self.word.push(ch);
        let top = self.nest.last().copied();
        let single = top == Some('\'');
        if !escaped && Some(ch) == top {
            self.nest.pop();
        } else if !escaped && !single {
            match ch {
                '`' => self.nest.push('`'),
                // In a quote only `$(` opens a group.
                '(' if top != Some('"') || self.body_ends_with('$') => self.nest.push(')'),
                '"' => self.nest.push('"'),
                '\'' if top != Some('"') => self.nest.push('\''),
                _ => {}
            }
        }
        self.escaped = ch == '\\' && !single && !escaped;
        if self.nest.is_empty() {
            self.bodies.push(std::mem::take(&mut self.body));
        } else {
            match self.body.last_mut() {
                Some((false, text)) => text.push(ch),
                _ => self.body.push((false, ch.to_string())),
            }
        }
    }

    fn body_ends_with(&self, ch: char) -> bool {
        self.body.last().is_some_and(|(_, text)| text.ends_with(ch))
    }

    /// A value put into the command, which the shell does not read again.
    pub(crate) fn value(&mut self, text: &str) {
        self.word.push_str(text);
        if !self.nest.is_empty() {
            self.body.push((true, text.to_string()));
        }
    }

    pub(crate) fn finish(mut self) -> Vec<Element> {
        self.end_word();
        // One that never closed is a syntax error, which runs nothing.
        for body in std::mem::take(&mut self.bodies) {
            let mut words = Self::default();
            for (value, text) in body {
                match value {
                    true => words.value(&text),
                    false => words.authored(&text),
                }
            }
            let inner = words.finish();
            if !inner.is_empty() {
                self.elements.push(Element::Substitution(inner));
            }
        }
        self.elements
    }

    fn end_word(&mut self) {
        if !self.word.is_empty() {
            let word = std::mem::take(&mut self.word);
            self.elements.push(Element::Word(word));
        }
    }
}

/// Tracks an open quote across words split on whitespace inside it.
pub(super) fn update_quote(quote: &mut Option<char>, word: &str) {
    let mut escaped = false;
    for ch in word.chars() {
        let was_escaped = std::mem::take(&mut escaped);
        match *quote {
            Some(open) => {
                if ch == open && !was_escaped {
                    *quote = None;
                }
                escaped = ch == '\\' && open == '"' && !was_escaped;
            }
            None => {
                if matches!(ch, '"' | '\'') && !was_escaped {
                    *quote = Some(ch);
                }
                escaped = ch == '\\' && !was_escaped;
            }
        }
    }
}

/// Advances past the rest of a quoted word that was split on whitespace.
pub(super) fn skip_quoted_tail(elements: &[Element], mut index: usize, word: &str) -> usize {
    let mut quote = None;
    update_quote(&mut quote, word);
    while quote.is_some() {
        let Some(Element::Word(next)) = elements.get(index) else {
            break;
        };
        update_quote(&mut quote, next);
        index += 1;
    }
    index
}
