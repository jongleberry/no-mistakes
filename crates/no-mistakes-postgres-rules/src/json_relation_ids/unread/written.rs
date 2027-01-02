//! Whether the part of a write that was not read may put JSON into a column.
use super::json_columns::JsonColumns;
use no_mistakes_postgres_engine::embedded::column_write_may_start_open;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

mod cursor;
use cursor::{Cursor, Stop};
mod target;
use target::Target;

/// False only when no statement in `known` can write a JSON column, whatever its
/// unread values are. `open` says that more text may follow.
pub(super) fn may_write_json(known: &str, open: bool, columns: &JsonColumns<'_>) -> bool {
    write_advice(known, open, columns).is_some()
}

pub(super) const UNKNOWN: &str =
    "Pass each possible SQL statement as a literal and bind the values separately.";

pub(super) fn write_advice(
    known: &str,
    open: bool,
    columns: &JsonColumns<'_>,
) -> Option<&'static str> {
    let tokens = match Tokenizer::new(&PostgreSqlDialect {}, known).tokenize() {
        Ok(tokens) => tokens,
        Err(_) => return column_write_may_start_open(known, open).then_some(UNKNOWN),
    };
    let tokens: Vec<_> = tokens
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut statements = tokens.split(|token| *token == Token::SemiColon).peekable();
    while let Some(statement) = statements.next() {
        let open = open && statements.peek().is_none();
        if statement.is_empty() {
            if open || tokens.is_empty() {
                return Some(UNKNOWN);
            }
        } else if statement_may(statement, open, columns) {
            return Some(match Cursor::new(statement).next_keyword() {
                Some(Keyword::WITH) => "Write out each CTE body and the final statement, including the target columns of any writes.",
                Some(Keyword::INSERT | Keyword::UPDATE | Keyword::MERGE) => "Spell out the target table, written columns and JSON keys, including any ON CONFLICT assignments.",
                _ => UNKNOWN,
            });
        }
    }
    None
}

fn statement_may(tokens: &[Token], open: bool, columns: &JsonColumns<'_>) -> bool {
    let mut cursor = Cursor::new(tokens);
    // An item can hide a write that this check of the written words misses.
    if cursor.eat(Keyword::WITH) {
        return with_may(&mut cursor, columns)
            || cursor.rest().is_empty()
            || statement_may(cursor.rest(), open, columns);
    }
    let text: Vec<String> = tokens.iter().map(Token::to_string).collect();
    column_write_may_start_open(&text.join(" "), open) && write_may(&mut cursor, open, columns)
}

fn write_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    match cursor.next_keyword() {
        Some(Keyword::INSERT) => insert_may(cursor, open, columns),
        Some(Keyword::UPDATE) => update_may(cursor, open, columns),
        Some(Keyword::MERGE) => merge_may(cursor, open, columns),
        _ => true,
    }
}

/// Whether an item of a `WITH` may write JSON. Stops at the statement after them.
fn with_may(cursor: &mut Cursor<'_>, columns: &JsonColumns<'_>) -> bool {
    cursor.eat(Keyword::RECURSIVE);
    loop {
        if cursor.name().is_none() {
            return true;
        }
        cursor.group();
        if !cursor.eat(Keyword::AS) {
            return true;
        }
        cursor.eat(Keyword::NOT);
        cursor.eat(Keyword::MATERIALIZED);
        let Some(item) = cursor.group() else {
            return true;
        };
        if item.is_empty() || statement_may(item, false, columns) {
            return true;
        }
        if !cursor.eat_token(&Token::Comma) {
            return false;
        }
    }
}

fn insert_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    if !cursor.eat(Keyword::INTO) {
        return true;
    }
    let Some(table) = Target::read(cursor, columns) else {
        return true;
    };
    if cursor.eat(Keyword::AS) && cursor.name().is_none() {
        return true;
    }
    let list = cursor.group();
    // The items of a `WITH` in front of the inserted rows may write as well.
    if cursor.eat(Keyword::WITH) && with_may(cursor, columns) {
        return true;
    }
    if list.map_or(table.json, |list| table.may_hold(list)) {
        return true;
    }
    // `ON CONFLICT … DO UPDATE SET` writes columns of its own.
    cursor.pass_unread(!table.json);
    match cursor.skip_to(&[Keyword::CONFLICT, Keyword::RETURNING], open) {
        Stop::Unread => return table.json,
        Stop::At(Keyword::CONFLICT) => {}
        _ => return false,
    }
    match cursor.skip_to(&[Keyword::SET, Keyword::NOTHING], open) {
        Stop::At(Keyword::SET) => table.assignments_may(cursor, open),
        Stop::At(_) => false,
        _ => table.json,
    }
}

fn update_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    cursor.eat(Keyword::ONLY);
    let Some(table) = Target::read(cursor, columns) else {
        return true;
    };
    cursor.pass_unread(!table.json);
    match cursor.skip_to(&[Keyword::SET], open) {
        Stop::At(_) => table.assignments_may(cursor, open),
        _ => table.json,
    }
}

/// Only a `MERGE` into a table without a JSON column is read.
fn merge_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    cursor.eat(Keyword::INTO);
    cursor.eat(Keyword::ONLY);
    let Some(table) = Target::read(cursor, columns).filter(|table| !table.json) else {
        return true;
    };
    cursor.pass_unread(true);
    loop {
        // An action does not end the search for the next one.
        let may = match cursor.skip_to(&[Keyword::SET, Keyword::INSERT], open) {
            Stop::At(Keyword::SET) => table.assignments_may(&mut cursor.clone(), open),
            Stop::At(_) => (cursor.group()).is_some_and(|list| table.may_hold(list)),
            _ => return false,
        };
        if may {
            return true;
        }
    }
}

#[cfg(test)]
mod tests;
