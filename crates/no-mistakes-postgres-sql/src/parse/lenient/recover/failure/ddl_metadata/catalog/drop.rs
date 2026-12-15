use super::super::Cursor;
use sqlparser::{ast::Ident, tokenizer::Token};
use std::collections::BTreeSet;

pub(super) fn parse<'a>(c: &mut Cursor<'a>) -> bool {
    if c.word("GROUP") {
        c.words(&["IF", "EXISTS"]);
        return list(c, Cursor::identifier);
    }
    // Tablespaces, unlike role groups, have exactly one unqualified name.
    if c.word("TABLESPACE") {
        c.words(&["IF", "EXISTS"]);
        return c.identifier();
    }
    // PG17 gram.y uses name_list here despite singular command-page synopses.
    if c.words(&["ACCESS", "METHOD"]) || c.word("LANGUAGE") || c.words(&["PROCEDURAL", "LANGUAGE"])
    {
        c.words(&["IF", "EXISTS"]);
        if !list(c, Cursor::identifier) {
            return false;
        }
        c.drop_behavior();
        return true;
    }
    if c.word("SUBSCRIPTION") {
        c.words(&["IF", "EXISTS"]);
        if !c.identifier() {
            return false;
        }
        c.drop_behavior();
        return true;
    }
    if c.word("ROUTINE") {
        return routine_schemas(c).is_some();
    }
    let item = if c.word("AGGREGATE") {
        Some(Cursor::aggregate_signature as fn(&mut Cursor<'a>) -> bool)
    } else if c.word("STATISTICS") {
        Some(Cursor::name as fn(&mut Cursor<'a>) -> bool)
    } else {
        None
    };
    if let Some(item) = item {
        c.words(&["IF", "EXISTS"]);
        if !list(c, item) {
            return false;
        }
        c.drop_behavior();
        return true;
    }
    if c.word("CAST") {
        c.words(&["IF", "EXISTS"]);
        if !c.token(Token::LParen)
            || !c.data_type()
            || !c.word("AS")
            || !c.data_type()
            || !c.token(Token::RParen)
        {
            return false;
        }
    } else if c.word("RULE") {
        c.words(&["IF", "EXISTS"]);
        if !c.identifier() || !c.word("ON") || !c.name() {
            return false;
        }
    } else {
        if !named_kind(c) {
            return false;
        }
        c.words(&["IF", "EXISTS"]);
        if !list(c, Cursor::name) {
            return false;
        }
    }
    c.drop_behavior();
    true
}

pub(in super::super) type RoutineScope = (Option<String>, BTreeSet<String>);

fn identifier(c: &Cursor<'_>, offset: usize) -> Option<String> {
    let Token::Word(word) = c.0.peek_nth_token(offset).token else {
        return None;
    };
    let mut ident = Ident::new(word.value);
    ident.quote_style = word.quote_style;
    Some(crate::idents::truncate_identifier(
        crate::idents::ident_key(&ident),
    ))
}

pub(in super::super) struct RoutineDrop {
    pub(in super::super) scope: Option<RoutineScope>,
    pub(in super::super) cascade: bool,
}

pub(in super::super) fn routine_schemas(c: &mut Cursor<'_>) -> Option<RoutineDrop> {
    c.words(&["IF", "EXISTS"]);
    let mut qualified = true;
    let mut schemas = BTreeSet::new();
    let mut database = None;
    loop {
        if c.0.peek_nth_token(1).token == Token::Period {
            let offset = if c.0.peek_nth_token(3).token == Token::Period {
                let name = identifier(c, 0)?;
                qualified &= database.as_ref().is_none_or(|db| db == &name);
                database = Some(name);
                2
            } else {
                0
            };
            schemas.insert(identifier(c, offset)?);
        } else {
            qualified = false;
        }
        if !c.routine_signature() {
            return None;
        }
        if !c.token(Token::Comma) {
            break;
        }
    }
    let cascade = c.word("CASCADE");
    if !cascade {
        c.word("RESTRICT");
    }
    Some(RoutineDrop {
        scope: (qualified && !cascade).then_some((database, schemas)),
        cascade,
    })
}

fn list<'a>(c: &mut Cursor<'a>, item: fn(&mut Cursor<'a>) -> bool) -> bool {
    if !item(c) {
        return false;
    }
    while c.token(Token::Comma) {
        if !item(c) {
            return false;
        }
    }
    true
}

fn named_kind(c: &mut Cursor<'_>) -> bool {
    c.word("CONVERSION")
        || (c.words(&["TEXT", "SEARCH"])
            && (c.word("CONFIGURATION")
                || c.word("DICTIONARY")
                || c.word("PARSER")
                || c.word("TEMPLATE")))
}
