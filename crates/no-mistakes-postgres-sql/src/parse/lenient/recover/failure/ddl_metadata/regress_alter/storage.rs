//! Column actions that change how values are stored or sampled, never what a column is.
use super::{option_names, options, signed_integer, table_header, Cursor};
use sqlparser::tokenizer::Token;

/// `ALTER TABLE` whose every action sets how a column is stored or sampled.
pub(in super::super) fn parse_column_storage(c: &mut Cursor<'_>) -> bool {
    if !c.words(&["ALTER", "TABLE"]) || !table_header(c) {
        return false;
    }
    while c.word("ALTER") && column_storage(c) {
        if !c.token(Token::Comma) {
            return true;
        }
    }
    false
}

fn column_storage(c: &mut Cursor<'_>) -> bool {
    c.word("COLUMN");
    if !c.identifier() {
        return false;
    }
    if c.words(&["SET", "STATISTICS"]) {
        return signed_integer(c) || c.word("DEFAULT");
    }
    if c.words(&["SET", "STORAGE"]) || c.words(&["SET", "COMPRESSION"]) {
        return c.word("DEFAULT") || c.identifier();
    }
    (c.word("SET") && options(c)) || (c.word("RESET") && option_names(c))
}
