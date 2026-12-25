//! Stand-ins for the interpolations of a template.
use crate::parse::lex_postgres_tokens;
use sqlparser::tokenizer::Token;

mod joins;
mod whole;

pub use joins::FragmentEdges;

/// One `${…}` of a template.
#[derive(Debug, Clone, Copy, Default)]
pub struct TemplateHole {
    /// Every SQL text the expression can be is read somewhere in this file: a
    /// trusted template or `""`, also behind a conditional, a `const` alias or
    /// an `.append()` call.
    pub known_fragment: bool,
    /// How a known fragment meets the text around it.
    pub edges: FragmentEdges,
    /// Lines the expression spans beyond its first.
    pub newlines: u32,
}

/// A template as one SQL text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderedTemplate {
    pub sql: String,
    /// An unread interpolation can add clauses or be a whole one.
    pub unread: bool,
}

/// Words after which an interpolation is one value or one name.
const VALUE_AFTER: &[&str] = &[
    "all",
    "and",
    "any",
    "as",
    "between",
    "by",
    "case",
    "distinct",
    "else",
    "except",
    "exists",
    "for",
    "from",
    "having",
    "ilike",
    "in",
    "intersect",
    "interval",
    "into",
    "is",
    "join",
    "like",
    "limit",
    "not",
    "offset",
    "on",
    "only",
    "or",
    "returning",
    "select",
    "set",
    "table",
    "then",
    "to",
    "union",
    "update",
    "using",
    "values",
    "when",
    "where",
    "with",
];
/// Words that stand right before a relation name. A statement fragment of this
/// file can follow some of them, as after `EXPLAIN ANALYZE`.
const NAME_BEFORE: &[&str] = &[
    "analyze",
    "cluster",
    "concurrently",
    "copy",
    "freeze",
    "full",
    "inherit",
    "lock",
    "of",
    "partition",
    "references",
    "truncate",
    "vacuum",
    "verbose",
    "view",
];
/// Words that begin a statement, so what precedes them is SQL, not a value.
const STATEMENT_AFTER: &[&str] = &["delete", "insert", "select", "update", "with"];

/// Join `quasis` around `holes`; `quasis` has one more item than `holes`. A
/// hole in a value or name position becomes `sql_placeholder_N`. One where
/// only more SQL fits is left out. Either way, unread text that may be a
/// clause is reported.
pub fn render_template(quasis: &[String], holes: &[TemplateHole]) -> RenderedTemplate {
    let mut rendered = RenderedTemplate::default();
    for (index, quasi) in quasis.iter().enumerate() {
        rendered.sql.push_str(quasi);
        let Some(hole) = holes.get(index) else {
            continue;
        };
        let after = &quasis[index + 1];
        let (before, next) = (quasi.chars().last(), after.chars().next());
        let glued = joins::glued(hole, before, next);
        // What follows a leading fragment is completed from its own first word.
        let left_out = hole.known_fragment && whole::leads_known(&rendered.sql, after);
        let named = !hole.known_fragment && names_relation(&rendered.sql);
        if !left_out && (glued || named || takes_value(&rendered.sql, after)) {
            rendered.unread |= !glued
                && !hole.known_fragment
                && (whole::is_clause(&rendered.sql, after)
                    || whole::leads_query(&rendered.sql, after));
            rendered
                .sql
                .push_str(&format!("sql_placeholder_{}", index + 1));
        } else {
            // A fragment that is always empty leaves the text around it joined.
            if !(hole.known_fragment && hole.edges.empty) {
                rendered.sql.push(' ');
            }
            rendered.unread |= !hole.known_fragment;
        }
        rendered
            .sql
            .extend(std::iter::repeat_n('\n', hole.newlines as usize));
    }
    rendered
}

fn words(sql: &str) -> (Vec<Token>, bool) {
    let (tokens, error) = lex_postgres_tokens(sql);
    let words = tokens
        .into_iter()
        .map(|token| token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    (words, error.is_some())
}

fn names_relation(before: &str) -> bool {
    matches!(words(before).0.last(), Some(Token::Word(word))
        if word.quote_style.is_none()
            && NAME_BEFORE.contains(&word.value.to_ascii_lowercase().as_str()))
}

fn wildcard(tokens: &[Token]) -> bool {
    match tokens.iter().rev().nth(1) {
        None | Some(Token::Comma | Token::Period | Token::LParen) => true,
        Some(Token::Word(word)) => matches!(
            word.value.to_ascii_lowercase().as_str(),
            "select" | "distinct" | "all" | "returning"
        ),
        _ => false,
    }
}

/// `AT TIME ZONE` takes one value. The type `timestamp with time zone` ends in
/// the same words and takes none.
fn at_time_zone(tokens: &[Token]) -> bool {
    let is = |token: &Token, word: &str| {
        matches!(token, Token::Word(found)
        if found.quote_style.is_none() && found.value.eq_ignore_ascii_case(word))
    };
    matches!(tokens, [.., at, time, zone]
        if is(at, "at") && is(time, "time") && is(zone, "zone"))
}

fn takes_value(before: &str, after: &str) -> bool {
    let (tokens, inside_quotes) = words(before);
    if inside_quotes || after.starts_with('.') {
        return true;
    }
    match tokens.last() {
        None | Some(Token::SemiColon) => !matches!(words(after).0.first(), Some(Token::Word(word))
            if STATEMENT_AFTER.contains(&word.value.to_ascii_lowercase().as_str())),
        Some(Token::Word(word)) => {
            word.quote_style.is_none()
                && (VALUE_AFTER.contains(&word.value.to_ascii_lowercase().as_str())
                    || at_time_zone(&tokens))
        }
        Some(Token::RParen | Token::RBracket | Token::Number(..)) => false,
        Some(
            Token::SingleQuotedString(_)
            | Token::NationalStringLiteral(_)
            | Token::EscapedStringLiteral(_)
            | Token::DollarQuotedString(_)
            | Token::HexStringLiteral(_)
            | Token::Placeholder(_),
        ) => false,
        // `SELECT *` is a whole list, unlike the `*` of a product.
        Some(Token::Mul) => !wildcard(&tokens),
        Some(_) => true,
    }
}
