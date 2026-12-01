use super::super::fragment_parse::{self, has_raw_hole, StarKey};
use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use crate::fx::FxHashMap;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Stars each piece of a helper narrows when read alone, for a helper whose
/// pieces do not join into one statement because they sit on different
/// branches (`if`/`else`, an early `return`). The stars only count when
/// no later piece is unrecoverable and no other piece reads a row whole
/// (`c.*`). `starts` holds each piece's first line in the joined text.
pub(super) fn narrowed_alone(
    fragments: &[CallSqlFragment],
    starts: &[usize],
) -> FxHashMap<StarKey, usize> {
    let mut merged: FxHashMap<StarKey, usize> = FxHashMap::default();
    let blocked_from = fragments
        .iter()
        .rposition(|f| f.assembly == CallSqlFragmentAssembly::Opaque || has_raw_hole(&f.sql))
        .map_or(0, |at| at + 1);
    for (index, fragment) in fragments.iter().enumerate().skip(blocked_from) {
        if reads_whole_row_elsewhere(fragments, index) {
            continue;
        }
        let Some(stars) = fragment_parse::narrowed_stars(&standalone(&fragment.sql)) else {
            continue;
        };
        let offset = starts[index] - 1;
        for (mut key, kept) in stars {
            key.0 += offset;
            *merged.entry(key).or_default() += kept;
        }
    }
    merged
}

fn standalone(sql: &str) -> String {
    let head = sql.split_whitespace().next().unwrap_or("");
    if head.eq_ignore_ascii_case("select") || head.eq_ignore_ascii_case("with") {
        sql.to_string()
    } else {
        format!("SELECT 1 {sql}")
    }
}

fn reads_whole_row_elsewhere(fragments: &[CallSqlFragment], index: usize) -> bool {
    let aliases = fragment_parse::parse_context(&standalone(&fragments[index].sql)).derived_aliases;
    fragments
        .iter()
        .enumerate()
        .any(|(at, fragment)| at != index && reads_row_whole(&fragment.sql, &aliases))
}

/// `x.*`, a `NATURAL` join, or a bare derived alias outside a relation slot
/// (`c IS NOT NULL`, `ORDER BY c`, `to_jsonb(c)`).
fn reads_row_whole(sql: &str, aliases: &[String]) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
        return true;
    };
    let code: Vec<&Token> = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    code.iter().enumerate().any(|(at, token)| {
        let previous = at.checked_sub(1).map(|before| code[before]);
        let distinct_from = matches!(previous, Some(Token::Word(w)) if w.keyword == Keyword::FROM)
            && matches!(at.checked_sub(2).map(|i| code[i]), Some(Token::Word(w)) if w.keyword == Keyword::DISTINCT);
        let next = code.get(at + 1);
        match token {
            Token::Mul => match previous {
                Some(Token::Period | Token::Comma) => true,
                Some(Token::Word(word)) => word.keyword == Keyword::SELECT,
                _ => false,
            },
            Token::Word(word) if word.keyword == Keyword::NATURAL => true,
            Token::Word(word) => {
                aliases.iter().any(|alias| alias.eq_ignore_ascii_case(&word.value))
                    && !matches!(next, Some(Token::Period))
                    && !matches!(previous, Some(Token::Period))
                    && (distinct_from || !in_relation_slot(previous))
            }
            _ => false,
        }
    })
}

fn in_relation_slot(previous: Option<&Token>) -> bool {
    match previous {
        Some(Token::Word(word)) => matches!(
            word.keyword,
            Keyword::NoKeyword | Keyword::FROM | Keyword::JOIN | Keyword::AS
        ),
        _ => false,
    }
}
