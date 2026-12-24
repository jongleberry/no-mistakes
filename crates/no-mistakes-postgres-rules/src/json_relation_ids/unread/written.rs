//! Whether the part of a write that was not read may put JSON into a column.
use super::json_columns::JsonColumns;
use no_mistakes_postgres_engine::embedded::column_write_may_start;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

mod cursor;
use cursor::{Cursor, Stop};

/// False only when no statement in `known` can write a JSON column, whatever its
/// unread values are. `open` says that more text may follow.
pub(super) fn may_write_json(known: &str, open: bool, columns: &JsonColumns<'_>) -> bool {
    let mut tokens = Vec::new();
    let read =
        Tokenizer::new(&PostgreSqlDialect {}, known).tokenize_with_location_into_buf(&mut tokens);
    if read.is_err() {
        return column_write_may_start(known);
    }
    let tokens: Vec<Token> = (tokens.into_iter().map(|token| token.token))
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut statements = tokens.split(|token| *token == Token::SemiColon).peekable();
    let mut may = tokens.is_empty();
    while let Some(statement) = statements.next() {
        let open = open && statements.peek().is_none();
        // Nothing after a `;` is a statement that was not read, if text may follow.
        may |= match statement {
            [] => open,
            _ => statement_may(statement, open, columns),
        };
    }
    may
}

fn statement_may(tokens: &[Token], open: bool, columns: &JsonColumns<'_>) -> bool {
    let text: Vec<String> = tokens.iter().map(Token::to_string).collect();
    column_write_may_start(&text.join(" ")) && write_may(&mut Cursor::new(tokens), open, columns)
}

fn write_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    match cursor.next_keyword() {
        Some(Keyword::SELECT | Keyword::DELETE | Keyword::VALUES | Keyword::TABLE) => false,
        Some(Keyword::WITH) => with_may(cursor, open, columns),
        Some(Keyword::INSERT) => insert_may(cursor, open, columns),
        Some(Keyword::UPDATE) => update_may(cursor, open, columns),
        Some(Keyword::MERGE) => {
            cursor.eat(Keyword::INTO);
            cursor.eat(Keyword::ONLY);
            !(cursor.name()).is_some_and(|table| columns.table_has_none(&table))
        }
        _ => true,
    }
}

/// A `WITH` item may write too, so each one has to be read.
fn with_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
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
            return write_may(cursor, open, columns);
        }
    }
}

fn insert_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    if !cursor.eat(Keyword::INTO) {
        return true;
    }
    let Some(table) = cursor.name() else {
        return true;
    };
    if cursor.eat(Keyword::AS) && cursor.name().is_none() {
        return true;
    }
    let list = cursor.group();
    // The items of a `WITH` in front of the inserted rows may write as well.
    if cursor.eat(Keyword::WITH) && with_may(cursor, false, columns) {
        return true;
    }
    if columns.table_has_none(&table) {
        return false;
    }
    if list.is_none_or(|list| any_may_hold(list, &table, columns)) {
        return true;
    }
    // `ON CONFLICT … DO UPDATE SET` writes columns of its own.
    match cursor.skip_to(&[Keyword::CONFLICT, Keyword::RETURNING], open) {
        Stop::Unread => return true,
        Stop::At(Keyword::CONFLICT) => {}
        _ => return false,
    }
    match cursor.skip_to(&[Keyword::SET, Keyword::NOTHING], open) {
        Stop::At(Keyword::SET) => assignments_may(cursor, open, &table, columns),
        Stop::At(_) => false,
        _ => true,
    }
}

fn update_may(cursor: &mut Cursor<'_>, open: bool, columns: &JsonColumns<'_>) -> bool {
    cursor.eat(Keyword::ONLY);
    let Some(table) = cursor.name() else {
        return true;
    };
    if columns.table_has_none(&table) {
        return false;
    }
    match cursor.skip_to(&[Keyword::SET], open) {
        Stop::At(_) => assignments_may(cursor, open, &table, columns),
        _ => true,
    }
}

/// The assignments after `SET`, up to the clause that ends them.
fn assignments_may(
    cursor: &mut Cursor<'_>,
    open: bool,
    table: &str,
    columns: &JsonColumns<'_>,
) -> bool {
    loop {
        let target = cursor.group().unwrap_or_else(|| cursor.until_equals());
        if any_may_hold(target, table, columns) || !cursor.eat_token(&Token::Eq) {
            return true;
        }
        match cursor.skip_value(open) {
            Stop::Unread => return true,
            Stop::At(Keyword::SET) => {}
            _ => return false,
        }
    }
}

/// Whether one of the comma-separated names may be a JSON column.
fn any_may_hold(names: &[Token], table: &str, columns: &JsonColumns<'_>) -> bool {
    names
        .split(|token| *token == Token::Comma)
        .any(|name| match name {
            [column] if cursor::is_name(column) => columns.may_hold(table, &column.to_string()),
            _ => true,
        })
}

#[cfg(test)]
mod tests;
