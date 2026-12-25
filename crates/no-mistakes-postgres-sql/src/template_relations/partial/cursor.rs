//! The tokens around one place of a text, moved along without lexing it again.
use super::UNREAD_PART;
use crate::parse::lex_postgres_tokens;
use crate::template_relations::holes::{fits_value, names_next_relation};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

pub(super) struct Cursor {
    tokens: Vec<TokenWithSpan>,
    index: usize,
    at: Location,
    /// Where the last token before this place ends.
    end: Location,
    /// The tokens before this place, with what fills the gaps among them.
    pub(super) before: Vec<Token>,
    /// Whether this place is inside a string, a quoted name or a comment.
    pub(super) in_token: bool,
}

impl Cursor {
    pub(super) fn new(sql: &str) -> Self {
        let blank = " ".repeat(UNREAD_PART.chars().count());
        Self {
            tokens: lex_postgres_tokens(&sql.replace(UNREAD_PART, &blank)).0,
            index: 0,
            at: Location { line: 1, column: 1 },
            end: Location { line: 1, column: 1 },
            before: Vec::new(),
            in_token: false,
        }
    }

    /// Move over `text`, which starts at this place.
    pub(super) fn advance(&mut self, text: &str) {
        for char in text.chars() {
            if char == '\n' {
                self.at.line += 1;
                self.at.column = 1;
            } else {
                self.at.column += 1;
            }
        }
        while let Some(token) = (self.tokens.get(self.index)).filter(|t| t.span.start < self.at) {
            self.end = token.span.end;
            if !matches!(token.token, Token::Whitespace(_)) {
                self.before.push(token.token.clone());
            }
            self.index += 1;
        }
        // An unclosed quote has no token.
        self.in_token = self.end > self.at || self.index == self.tokens.len();
    }

    pub(super) fn next(&self) -> Option<&Token> {
        let mut rest = self.tokens[self.index..].iter().map(|token| &token.token);
        rest.find(|token| !matches!(token, Token::Whitespace(_)))
    }

    /// Leave out the token that starts here.
    pub(super) fn skip(&mut self) {
        self.index += 1;
    }

    /// Whether the generated value that starts here is one value or one name.
    pub(super) fn takes_value(&self) -> bool {
        let after = self.tokens.get(self.index + 1..).unwrap_or_default();
        let next = after
            .iter()
            .map(|token| &token.token)
            .find(|token| !matches!(token, Token::Whitespace(_)));
        self.in_token
            || next == Some(&Token::Period)
            || names_next_relation(&self.before)
            || fits_value(&self.before, next)
    }
}
