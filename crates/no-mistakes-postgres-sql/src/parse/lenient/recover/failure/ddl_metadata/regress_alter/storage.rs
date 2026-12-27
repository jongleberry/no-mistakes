//! Actions on how values are stored, sampled or counted. The schema replay records none of that.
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
    if c.words(&["SET", "STORAGE"]) {
        return ["PLAIN", "EXTERNAL", "EXTENDED", "MAIN", "DEFAULT"]
            .iter()
            .any(|mode| c.word(mode));
    }
    if c.words(&["SET", "COMPRESSION"]) {
        return c.word("DEFAULT") || c.identifier();
    }
    (c.word("SET") && options(c)) || (c.word("RESET") && option_names(c))
}

/// `ALTER SEQUENCE` whose every action sets its counter or storage. A column default spells
/// the sequence's name and schema, and the replay records its owner, so `RENAME`,
/// `SET SCHEMA` and `OWNED BY` are left out.
pub(in super::super) fn parse_sequence_values(c: &mut Cursor<'_>) -> bool {
    if !c.words(&["ALTER", "SEQUENCE"]) {
        return false;
    }
    c.words(&["IF", "EXISTS"]);
    if !c.name() {
        return false;
    }
    if c.words(&["SET", "LOGGED"]) || c.words(&["SET", "UNLOGGED"]) {
        return true;
    }
    while sequence_value(c) {
        if c.0.peek_token().token == Token::EOF {
            return true;
        }
    }
    false
}

fn sequence_value(c: &mut Cursor<'_>) -> bool {
    if c.word("AS") {
        return c.data_type();
    }
    if c.word("NO") {
        return ["MINVALUE", "MAXVALUE", "CYCLE"].iter().any(|w| c.word(w));
    }
    if c.word("RESTART") {
        return signed_integer(c) || !c.word("WITH") || signed_integer(c);
    }
    if c.word("INCREMENT") {
        c.word("BY");
        return signed_integer(c);
    }
    if c.word("START") {
        c.word("WITH");
        return signed_integer(c);
    }
    c.word("CYCLE")
        || (["MINVALUE", "MAXVALUE", "CACHE"].iter().any(|w| c.word(w)) && signed_integer(c))
}
