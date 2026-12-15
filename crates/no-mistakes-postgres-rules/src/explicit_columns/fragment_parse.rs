use super::fragment_ast::{self, FragmentStar, SYNTHETIC_TARGET};
use no_mistakes_postgres_sql::parse::parse_postgres_sql;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Span, Token, TokenWithSpan, Tokenizer};

mod clauses;
mod context;
#[cfg(test)]
mod coverage_tests;
mod cte_scope;
#[cfg(test)]
mod cte_scope_tests;
#[cfg(test)]
mod edge_tests;
mod joined;
mod readers;
#[cfg(test)]
mod review_tests;
mod row_wildcard;
#[cfg(test)]
mod tests;
mod token_scopes;
mod tokens;
use context::extract_context_from_tokens;
pub(super) use cte_scope::visible_ctes_for_stars;
pub(super) use joined::{has_raw_hole, narrowed_stars, star_key, StarKey};
pub(super) use readers::is_select_star_prev;
use readers::{read_cte_name, read_optional_alias, read_table_and_alias, skip_paren_group};
pub(super) use token_scopes::in_closed_query;

#[derive(Debug, Default)]
pub(super) struct OuterScope {
    pub(super) opaque_columns: bool,
    pub(super) ctes: Vec<String>,
    pub(super) mutation_target: Option<(String, Option<String>)>,
    pub(super) relations: Vec<(String, Option<String>)>,
    pub(super) join_aliases: Vec<(String, String)>,
    pub(super) derived_aliases: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct FragmentContext {
    pub(super) ctes: Vec<String>,
    pub(super) derived_aliases: Vec<String>,
    pub(super) column_aliased_relations: Vec<(String, Option<String>)>,
    pub(super) explicit_columns: Vec<String>,
    pub(super) has_derived_from: bool,
    pub(super) join_aliases: Vec<(String, String)>,
    pub(super) mutation_target: Option<(String, Option<String>)>,
    pub(super) from_relations: Vec<(String, Option<String>)>,
    pub(super) outer_scopes: Vec<OuterScope>,
    pub(super) derived_queries: Vec<Location>,
    pub(super) function_arguments: Vec<(Location, Span)>,
}

pub(super) fn parse_context(prefix: &str) -> FragmentContext {
    let mut ctx = FragmentContext::default();
    let toks = tokenize(prefix);
    extract_context_from_tokens(&toks, &mut ctx);
    ctx
}

pub(super) fn extract_fragment_stars(sql: &str, context_sql: Option<&str>) -> Vec<FragmentStar> {
    if !sql.contains('*')
        && !sql
            .as_bytes()
            .windows(5)
            .any(|w| w.eq_ignore_ascii_case(b"table"))
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    let open = context_sql
        .map(|prefix| clauses::open_clause_at_end(&tokenize(prefix)))
        .unwrap_or_default();
    if let Ok(statements) = parse_postgres_sql(sql) {
        if !statements.is_empty() {
            fragment_ast::collect_statements(&statements, open.in_exists, &mut out);
            return out;
        }
    }
    let toks = tokenize(sql);
    if let Some((_, token)) = next_code(&toks, 0) {
        let wrapped = if is_kw(token, Keyword::RETURNING) {
            Some((format!("DELETE FROM {SYNTHETIC_TARGET} "), false))
        } else if matches!(token.token, Token::Comma) && (open.select || open.returning) {
            let prefix = if open.returning {
                format!("DELETE FROM {SYNTHETIC_TARGET} RETURNING 1 ")
            } else {
                "SELECT 1 ".to_string()
            };
            Some((prefix, !open.returning && open.in_exists))
        } else if open.select && open.expects_expr {
            Some(("SELECT ".to_string(), open.in_exists))
        } else if open.returning && open.expects_expr {
            Some((format!("DELETE FROM {SYNTHETIC_TARGET} RETURNING "), false))
        } else {
            None
        };
        if let Some((prefix, in_exists)) = wrapped {
            if collect_wrapped(&prefix, sql, in_exists, &mut out) {
                return out;
            }
        }
    }
    tokens::extract_stars(sql, &toks, open, &mut out);
    out
}

fn collect_wrapped(prefix: &str, sql: &str, in_exists: bool, out: &mut Vec<FragmentStar>) -> bool {
    let Ok(statements) = parse_postgres_sql(&format!("{prefix}{sql}")) else {
        return false;
    };
    let start = out.len();
    fragment_ast::collect_statements(&statements, in_exists, out);
    let offset = prefix.chars().count();
    for star in &mut out[start..] {
        if star.line == 1 {
            star.column = star.column.saturating_sub(offset).max(1);
        }
    }
    true
}

pub(super) fn tokenize(sql: &str) -> Vec<TokenWithSpan> {
    let mut tokens = Vec::new();
    let _ = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut tokens);
    tokens
}

pub(super) fn next_code(
    tokens: &[TokenWithSpan],
    mut index: usize,
) -> Option<(usize, &TokenWithSpan)> {
    while let Some(token) = tokens.get(index) {
        if !matches!(token.token, Token::Whitespace(_)) {
            return Some((index, token));
        }
        index += 1;
    }
    None
}

pub(super) fn is_kw(token: &TokenWithSpan, keyword: Keyword) -> bool {
    matches!(&token.token, Token::Word(word) if word.keyword == keyword)
}

pub(super) fn word_value(token: &TokenWithSpan) -> Option<String> {
    match &token.token {
        Token::Word(word) => Some(if word.quote_style.is_some() {
            word.value.clone()
        } else {
            word.value.to_ascii_lowercase()
        }),
        _ => None,
    }
}

pub(super) fn update_paren_depth(token: &TokenWithSpan, depth: &mut usize) -> bool {
    match &token.token {
        Token::LParen => {
            *depth += 1;
            true
        }
        Token::RParen => {
            *depth = depth.saturating_sub(1);
            true
        }
        _ => false,
    }
}

pub(super) fn starts_with_query(tokens: &[TokenWithSpan]) -> bool {
    tokens
        .iter()
        .find(|t| !matches!(t.token, Token::Whitespace(_)))
        .is_some_and(|t| {
            is_kw(t, Keyword::SELECT) || is_kw(t, Keyword::WITH) || is_kw(t, Keyword::VALUES)
        })
}

pub(super) fn find_qualified(relations: &[(String, Option<String>)], q: &str) -> Option<String> {
    relations
        .iter()
        .find(|(_, a)| a.as_deref() == Some(q))
        .or_else(|| {
            relations.iter().find(|(t, a)| {
                a.is_none()
                    && (t == q || no_mistakes_postgres_sql::idents::relation_suffix_key(t) == q)
            })
        })
        .map(|(t, _)| t.clone())
}
