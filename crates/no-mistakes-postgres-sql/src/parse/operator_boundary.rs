//! Keep PostgreSQL comments and trailing +/- signs out of adjacent custom operator tokens.
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, TokenizerError, Whitespace};
use std::{borrow::Cow, collections::BTreeMap};

mod scan;
use scan::{separator_locations, Insertion};

pub(super) struct Prepared<'a> {
    sql: Cow<'a, str>,
    inserted_spaces: Vec<Insertion>,
    columns_by_line: BTreeMap<u64, Vec<u64>>,
}

impl<'a> Prepared<'a> {
    pub(super) fn new(sql: &'a str) -> Self {
        let inserted_spaces = separator_locations(sql);
        if inserted_spaces.is_empty() {
            return Self {
                sql: Cow::Borrowed(sql),
                inserted_spaces,
                columns_by_line: BTreeMap::new(),
            };
        }

        let mut projected = String::with_capacity(sql.len() + inserted_spaces.len());
        let mut previous = 0;
        let mut columns_by_line = BTreeMap::<u64, Vec<u64>>::new();
        for insertion in &inserted_spaces {
            projected.push_str(&sql[previous..insertion.offset]);
            projected.push(' ');
            previous = insertion.offset;
            columns_by_line
                .entry(insertion.prepared.line)
                .or_default()
                .push(insertion.prepared.column);
        }
        projected.push_str(&sql[previous..]);
        Self {
            sql: Cow::Owned(projected),
            inserted_spaces,
            columns_by_line,
        }
    }

    pub(super) fn sql(&self) -> &str {
        &self.sql
    }

    pub(in crate::parse) fn into_sql(self) -> Cow<'a, str> {
        self.sql
    }

    /// Remove inserted separators and map tokenizer locations back to `sql`.
    pub(super) fn restore(&self, tokens: &mut Vec<TokenWithSpan>) {
        if self.inserted_spaces.is_empty() {
            return;
        }
        let mut next = 0;
        tokens.retain(|token| {
            while self
                .inserted_spaces
                .get(next)
                .is_some_and(|insertion| before(insertion.prepared, token.span.start))
            {
                next += 1;
            }
            let inserted = self
                .inserted_spaces
                .get(next)
                .is_some_and(|insertion| insertion.prepared == token.span.start);
            if inserted {
                next += 1;
            }
            !inserted || !matches!(token.token, Token::Whitespace(Whitespace::Space))
        });
        for token in tokens {
            remap(&mut token.span.start, &self.columns_by_line);
            remap(&mut token.span.end, &self.columns_by_line);
        }
    }

    pub(super) fn restore_error(&self, error: &mut TokenizerError) {
        if !self.inserted_spaces.is_empty() {
            remap(&mut error.location, &self.columns_by_line);
        }
    }
}

fn before(left: Location, right: Location) -> bool {
    (left.line, left.column) < (right.line, right.column)
}

fn remap(location: &mut Location, columns_by_line: &BTreeMap<u64, Vec<u64>>) {
    let count = columns_by_line.get(&location.line).map_or(0, |columns| {
        columns.partition_point(|column| *column < location.column) as u64
    });
    location.column -= count;
}

mod tokenize;
pub(super) use tokenize::tokenize_located_with_unescape;
pub use tokenize::{tokenize, tokenize_with_location, tokenize_with_unescape};

#[cfg(test)]
mod tests;
