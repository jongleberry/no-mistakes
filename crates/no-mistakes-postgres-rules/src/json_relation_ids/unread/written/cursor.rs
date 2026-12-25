//! Steps through the tokens of one statement whose unread parts are markers.
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

mod value;
use value::asks_for_value;

/// Where a search for a clause ended.
pub(super) enum Stop {
    At(Keyword),
    End,
    /// An unread part, or text that follows, can hold the clause.
    Unread,
}

#[derive(Clone)]
pub(super) struct Cursor<'a> {
    tokens: &'a [Token],
    at: usize,
    pass_unread: bool,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            at: 0,
            pass_unread: false,
        }
    }

    /// Goes on behind an unread part, to look only for what is written out.
    pub(super) fn pass_unread(&mut self, pass: bool) {
        self.pass_unread = pass;
    }

    pub(super) fn rest(&self) -> &'a [Token] {
        self.tokens.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    pub(super) fn next_keyword(&mut self) -> Option<Keyword> {
        let found = self.peek().and_then(keyword);
        self.at += 1;
        found
    }

    pub(super) fn eat(&mut self, wanted: Keyword) -> bool {
        let found = self.peek().and_then(keyword) == Some(wanted);
        self.at += usize::from(found);
        found
    }

    pub(super) fn eat_token(&mut self, wanted: &Token) -> bool {
        let found = self.peek() == Some(wanted);
        self.at += usize::from(found);
        found
    }

    /// A name with its schema, or `None` when a part of it is not read.
    pub(super) fn name(&mut self) -> Option<String> {
        let mut name = String::new();
        loop {
            let part = self.peek().filter(|token| is_name(token))?;
            name.push_str(&part.to_string());
            self.at += 1;
            if !self.eat_token(&Token::Period) {
                return Some(name);
            }
            name.push('.');
        }
    }

    /// The tokens in a `(…)` that starts here.
    pub(super) fn group(&mut self) -> Option<&'a [Token]> {
        (self.peek() == Some(&Token::LParen)).then(|| self.enclosed())?
    }

    /// The tokens up to the bracket that closes the one here.
    fn enclosed(&mut self) -> Option<&'a [Token]> {
        let start = self.at + 1;
        let mut depth = 0_usize;
        for (index, token) in self.tokens.iter().enumerate().skip(self.at) {
            match token {
                Token::LParen | Token::LBracket => depth += 1,
                Token::RParen | Token::RBracket if depth == 1 => {
                    self.at = index + 1;
                    return Some(&self.tokens[start..index]);
                }
                Token::RParen | Token::RBracket => depth -= 1,
                _ => {}
            }
        }
        None
    }

    /// The target of an assignment: the text up to its `=`.
    pub(super) fn until_equals(&mut self) -> &'a [Token] {
        let rest = &self.tokens[self.at.min(self.tokens.len())..];
        let end = rest.iter().position(|token| *token == Token::Eq);
        let target = &rest[..end.unwrap_or(rest.len())];
        self.at += target.len();
        target
    }

    /// Moves behind the first of `wanted` outside parentheses. `open` says that
    /// more text may follow the tokens.
    pub(super) fn skip_to(&mut self, wanted: &[Keyword], open: bool) -> Stop {
        self.skip(open, |token| {
            keyword(token).filter(|found| wanted.contains(found))
        })
    }

    /// Moves behind the assigned value: `At(SET)` when another assignment follows.
    pub(super) fn skip_value(&mut self, open: bool) -> Stop {
        let mut distinct = false;
        self.skip(open, |token| {
            let after_distinct =
                std::mem::replace(&mut distinct, keyword(token) == Some(Keyword::DISTINCT));
            match keyword(token) {
                // `a IS DISTINCT FROM b` is a value.
                Some(Keyword::FROM) if after_distinct => None,
                Some(end @ (Keyword::FROM | Keyword::WHERE | Keyword::RETURNING)) => Some(end),
                _ => (*token == Token::Comma).then_some(Keyword::SET),
            }
        })
    }

    fn skip(&mut self, open: bool, mut stop: impl FnMut(&Token) -> Option<Keyword>) -> Stop {
        while let Some(token) = self.peek() {
            if matches!(token, Token::LParen | Token::LBracket) {
                if self.enclosed().is_none() {
                    return Stop::Unread;
                }
                continue;
            }
            if is_marker(token) && !self.pass_unread && !self.at_value() {
                return Stop::Unread;
            }
            self.at += 1;
            if let Some(found) = stop(token) {
                return Stop::At(found);
            }
        }
        if open {
            Stop::Unread
        } else {
            Stop::End
        }
    }

    /// Whether the token before asks for a value. An unread part there is one,
    /// and an unread part anywhere else may be the next clause.
    fn at_value(&self) -> bool {
        self.tokens.get(..self.at).is_some_and(asks_for_value)
    }
}

fn keyword(token: &Token) -> Option<Keyword> {
    match token {
        Token::Word(word) if word.quote_style.is_none() => Some(word.keyword),
        _ => None,
    }
}

pub(super) fn is_name(token: &Token) -> bool {
    matches!(token, Token::Word(_)) && !is_marker(token)
}

/// A marker can also be a part of a name, as in `events_${year}`.
pub(super) fn is_marker(token: &Token) -> bool {
    match token {
        Token::Word(word) => {
            word.value.contains("sql_placeholder_")
                || word.value.contains(['\u{10FFFE}', '\u{10FFFF}'])
        }
        Token::Char('\0') => true,
        _ => false,
    }
}
