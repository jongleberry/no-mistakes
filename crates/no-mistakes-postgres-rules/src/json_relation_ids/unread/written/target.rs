//! The table that a statement writes.
use super::super::json_columns::JsonColumns;
use super::cursor::{is_marker, is_name, Cursor, Stop};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

pub(super) struct Target<'a> {
    name: String,
    columns: &'a JsonColumns<'a>,
    /// Whether an unread column of the table may be a JSON column.
    pub(super) json: bool,
}

impl<'a> Target<'a> {
    /// `None` when the name is not read.
    pub(super) fn read(cursor: &mut Cursor<'_>, columns: &'a JsonColumns<'a>) -> Option<Self> {
        let name = cursor.name()?;
        let json = !columns.table_has_none(&name);
        Some(Self {
            name,
            columns,
            json,
        })
    }

    /// Whether one of the comma-separated names may be a JSON column. A name that
    /// the catalog does not have is one: its migration may not be in the catalog.
    pub(super) fn may_hold(&self, names: &[Token]) -> bool {
        let names = names.split(|token| *token == Token::Comma);
        names.into_iter().any(|name| match name {
            // A field or an element, as in `address.city`, is a part of its column.
            [column] | [column, Token::Period | Token::LBracket, ..]
                if is_name(column) && !name.iter().any(is_marker) =>
            {
                self.columns.may_hold(&self.name, &column.to_string())
            }
            _ => self.json,
        })
    }

    /// The assignments after `SET`, up to the clause that ends them.
    pub(super) fn assignments_may(&self, cursor: &mut Cursor<'_>, open: bool) -> bool {
        loop {
            let target = cursor.group().unwrap_or_else(|| cursor.until_equals());
            if !cursor.eat_token(&Token::Eq) {
                return self.json;
            }
            if self.may_hold(target) {
                return true;
            }
            match cursor.skip_value(open) {
                Stop::Unread => return self.json,
                Stop::At(Keyword::SET) => {}
                _ => return false,
            }
        }
    }
}
