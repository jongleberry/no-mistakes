//! SQL that fits in a gap. Every name in it is the outer stand-in, which is
//! never reported as a relation.
use crate::template_relations::holes::fits_value;
use sqlparser::tokenizer::Token;

const VALUE: &str = "__nm_outer";
const ROW: &str = "(__nm_outer)";
const ASSIGNMENT: &str = "__nm_outer = __nm_outer";
const CASE_ARM: &str = "WHEN __nm_outer THEN __nm_outer";
const QUERY: &str = "SELECT 1";
const NESTED_QUERY: &str = "(SELECT 1)";
const COMMON_TABLE: &str = "__nm_outer AS (SELECT 1)";

/// Words after which a gap can be a whole clause that the text after it
/// continues with another operand.
const CLAUSE_AFTER: &[&str] = &[
    "and",
    "by",
    "distinct",
    "having",
    "not",
    "on",
    "or",
    "returning",
    "select",
    "set",
    "where",
];
/// Words that open a parenthesis with a query in it.
const QUERY_IN: &[&str] = &[
    "all",
    "as",
    "except",
    "exists",
    "from",
    "intersect",
    "join",
    "lateral",
    "materialized",
    "union",
];
const STATEMENTS: &[&str] = &["delete", "insert", "merge", "select", "update"];
/// Words that continue after an operand rather than being one.
const CONTINUES: &[&str] = &[
    "and",
    "as",
    "asc",
    "between",
    "collate",
    "cross",
    "desc",
    "do",
    "else",
    "end",
    "except",
    "fetch",
    "for",
    "from",
    "full",
    "group",
    "having",
    "ilike",
    "in",
    "inner",
    "intersect",
    "is",
    "join",
    "left",
    "like",
    "limit",
    "natural",
    "not",
    "nulls",
    "offset",
    "on",
    "or",
    "order",
    "returning",
    "right",
    "set",
    "similar",
    "then",
    "union",
    "using",
    "values",
    "when",
    "where",
    "window",
];

/// What stands in for a gap between `tokens` and `next`.
pub(super) fn stand_in(tokens: &[Token], next: Option<&Token>) -> &'static str {
    let Some((last, rest)) = tokens.split_last() else {
        return "";
    };
    let word = keyword(last);
    let word = word.as_deref().unwrap_or_default();
    let previous = rest.last().and_then(keyword);
    let previous = previous.as_deref().unwrap_or_default();
    let next_word = next.and_then(keyword);
    let next_word = next_word.as_deref().unwrap_or_default();
    let fits = next == Some(&Token::Period) || fits_value(tokens, next);
    let arm = next.is_none() || matches!(next_word, "else" | "end" | "when");
    if arm && in_case(tokens) && (word == "case" || !fits) {
        return CASE_ARM;
    }
    // The query after a list of common table expressions is not one of them.
    let in_list = *last == Token::Comma && !STATEMENTS.contains(&next_word);
    let starts_clause = in_list || *last == Token::LParen || CLAUSE_AFTER.contains(&word);
    if !fits || starts_clause && next.is_some_and(is_operand) {
        return "";
    }
    let combined = |word: &str| matches!(word, "union" | "intersect" | "except");
    match word {
        "in" | "values" => ROW,
        "set" => ASSIGNMENT,
        "exists" => NESTED_QUERY,
        "is" => "NULL",
        "not" if previous == "is" => "NULL",
        "all" | "distinct" if combined(previous) => QUERY,
        _ if combined(word) => QUERY,
        _ if *last == Token::LParen && QUERY_IN.contains(&previous) => QUERY,
        _ if *last == Token::Comma => list_item(rest),
        _ => VALUE,
    }
}

/// One more item of the list `before` ends in.
fn list_item(before: &[Token]) -> &'static str {
    let mut depth = 0;
    for token in before.iter().rev() {
        match token {
            Token::RParen => depth += 1,
            Token::LParen if depth == 0 => break,
            Token::LParen => depth -= 1,
            _ if depth > 0 => {}
            token => match keyword(token).as_deref() {
                Some("values") => return ROW,
                Some("set") => return ASSIGNMENT,
                Some("with") => return COMMON_TABLE,
                Some("by" | "from" | "returning" | "select" | "using" | "where") => break,
                _ => {}
            },
        }
    }
    VALUE
}

/// Whether the innermost thing left open is a `CASE`.
fn in_case(tokens: &[Token]) -> bool {
    let mut open = Vec::new();
    for token in tokens {
        match (token, keyword(token).as_deref()) {
            (Token::LParen, _) => open.push(false),
            (_, Some("case")) => open.push(true),
            (Token::RParen, _) | (_, Some("end")) => {
                open.pop();
            }
            _ => {}
        }
    }
    open.last() == Some(&true)
}

fn is_operand(token: &Token) -> bool {
    match token {
        Token::LParen
        | Token::Number(..)
        | Token::Placeholder(_)
        | Token::SingleQuotedString(_)
        | Token::EscapedStringLiteral(_)
        | Token::DollarQuotedString(_) => true,
        Token::Word(_) => keyword(token).is_none_or(|word| !CONTINUES.contains(&word.as_str())),
        _ => false,
    }
}

fn keyword(token: &Token) -> Option<String> {
    match token {
        Token::Word(word) if word.quote_style.is_none() => Some(word.value.to_ascii_lowercase()),
        _ => None,
    }
}
