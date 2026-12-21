use super::super::fragment_parse::{self, has_raw_hole, StarKey};
use super::helper_paths::branches;
use no_mistakes_postgres_engine::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use no_mistakes_postgres_engine::fx::FxHashMap;
use no_mistakes_postgres_sql::idents::relation_part_key;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Stars each piece of a helper narrows when read alone, for a helper whose
/// pieces cannot be assembled or its alternatives exceed the limit. The stars
/// only count when no compatible piece obscures the SQL or reads a row whole
/// (`c.*`).
pub(super) fn narrowed_alone(
    fragments: &[CallSqlFragment],
    starts: &[usize],
) -> FxHashMap<StarKey, usize> {
    let mut merged: FxHashMap<StarKey, usize> = FxHashMap::default();
    let opaque: Vec<_> = fragments
        .iter()
        .enumerate()
        .filter(|(_, f)| f.assembly == CallSqlFragmentAssembly::Opaque || has_raw_hole(&f.sql))
        .collect();
    for (index, fragment) in fragments.iter().enumerate() {
        if opaque
            .iter()
            .rev()
            .take_while(|(at, _)| *at >= index)
            .any(|(_, tail)| compatible_arms(branches(fragment), tail))
        {
            continue;
        }
        let sql = &fragment.sql;
        let statement = format!("{}{sql}", super::helper_paths::helper_head(sql));
        let Some(narrowed) =
            fragment_parse::narrowed_stars(&statement).filter(|narrowed| !narrowed.is_empty())
        else {
            continue;
        };
        if reads_whole_row_elsewhere(fragments, index, &statement) {
            continue;
        }
        let offset = starts[index] - 1;
        for (mut key, kept) in narrowed {
            key.0 += offset;
            *merged.entry(key).or_default() += kept;
        }
    }
    merged
}

fn reads_whole_row_elsewhere(fragments: &[CallSqlFragment], index: usize, statement: &str) -> bool {
    let aliases = fragment_parse::parse_context(statement).derived_aliases;
    let branches_at_star = branches(&fragments[index]);
    fragments.iter().enumerate().any(|(at, fragment)| {
        at != index
            && compatible_arms(branches_at_star, fragment)
            && reads_row_whole(&fragment.sql, &aliases)
    })
}

fn compatible_arms(branches_at_star: &[(u32, bool)], fragment: &CallSqlFragment) -> bool {
    !branches_at_star
        .iter()
        .any(|&(branch, arm)| branches(fragment).contains(&(branch, !arm)))
}

/// `x.*`, a `NATURAL` join, or a bare derived alias outside a relation slot
/// (`c IS NOT NULL`, `ORDER BY c`, `to_jsonb(c)`).
fn reads_row_whole(sql: &str, aliases: &[String]) -> bool {
    let Ok(mut tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location() else {
        return true;
    };
    tokens.retain(|token| !matches!(token.token, Token::Whitespace(_)));
    tokens.iter().enumerate().any(|(at, token)| {
        let previous = at.checked_sub(1);
        match &token.token {
            Token::Mul => previous.is_some_and(|idx| {
                let before = &tokens[idx];
                matches!(before.token, Token::Period)
                    || ((matches!(before.token, Token::Comma)
                        || fragment_parse::is_select_star_prev(&tokens, idx, before))
                        && !fragment_parse::in_closed_query(&tokens, at))
            }),
            Token::Word(word) if word.keyword == Keyword::NATURAL => true,
            Token::Word(_) => {
                if !fragment_parse::word_value(token)
                    .is_some_and(|name| aliases.contains(&relation_part_key(&name)))
                {
                    return false;
                }
                let before = previous.map(|idx| &tokens[idx].token);
                let next = tokens.get(at + 1).map(|token| &token.token);
                let distinct_from = matches!(before, Some(Token::Word(w)) if w.keyword == Keyword::FROM)
                    && at.checked_sub(2)
                        .is_some_and(|idx| fragment_parse::is_kw(&tokens[idx], Keyword::DISTINCT));
                !matches!(next, Some(Token::Period))
                    && !matches!(before, Some(Token::Period))
                    && (distinct_from || !in_relation_slot(before))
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
