use super::super::fragment_parse::{self, has_raw_hole, StarKey};
use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use crate::fx::FxHashMap;
use sqlparser::dialect::PostgreSqlDialect;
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
    fragments
        .iter()
        .enumerate()
        .any(|(at, fragment)| at != index && has_qualified_wildcard(&fragment.sql))
}

fn has_qualified_wildcard(sql: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
        return true;
    };
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)));
    let mut previous = code.next();
    code.any(|token| {
        let hit = matches!(previous, Some(Token::Period)) && matches!(token, Token::Mul);
        previous = Some(token);
        hit
    })
}
