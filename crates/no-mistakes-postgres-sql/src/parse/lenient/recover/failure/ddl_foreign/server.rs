use super::Cursor;
use crate::idents::{ident_key, truncate_identifier};
use crate::schema_state::SqlSchemaForeignServerChange as Change;
use sqlparser::ast::Ident;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(crate) fn schema_change(statement: &[&TokenWithSpan]) -> Option<Change> {
    if !matches!(statement.first().map(|token| &token.token),
        Some(Token::Word(word)) if matches!(word.keyword, Keyword::ALTER | Keyword::DROP))
        || !matches!(statement.get(1).map(|token| &token.token),
            Some(Token::Word(word)) if matches!(word.keyword, Keyword::SERVER | Keyword::FOREIGN))
    {
        return None;
    }
    let tokens: Vec<_> = statement.iter().map(|token| &token.token).collect();
    let mut cursor = Cursor {
        tokens: &tokens,
        at: 0,
    };
    let rename_wrapper = cursor.words(&["ALTER", "FOREIGN", "DATA", "WRAPPER"]);
    let change = if rename_wrapper || cursor.words(&["ALTER", "SERVER"]) {
        let old = identifier(&mut cursor)?;
        if !cursor.words(&["RENAME", "TO"]) {
            return None;
        }
        Change::Rename {
            old,
            new: identifier(&mut cursor)?,
            wrapper: rename_wrapper,
        }
    } else {
        let wrappers = cursor.words(&["DROP", "FOREIGN", "DATA", "WRAPPER"]);
        if !wrappers && !cursor.words(&["DROP", "SERVER"]) {
            return None;
        }
        cursor.words(&["IF", "EXISTS"]);
        let mut names = vec![identifier(&mut cursor)?];
        while cursor.comma() {
            names.push(identifier(&mut cursor)?);
        }
        let cascade = cursor.word("CASCADE");
        if !cascade {
            cursor.word("RESTRICT");
        }
        Change::Drop {
            names,
            wrappers,
            cascade,
        }
    };
    (cursor.at == tokens.len()).then_some(change)
}

fn identifier(cursor: &mut Cursor<'_>) -> Option<String> {
    let Token::Word(word) = cursor.tokens.get(cursor.at)? else {
        return None;
    };
    cursor.identifier().then(|| {
        let mut ident = Ident::new(&word.value);
        ident.quote_style = word.quote_style;
        truncate_identifier(ident_key(&ident))
    })
}
