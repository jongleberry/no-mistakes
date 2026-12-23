//! Interpolations that sit where one value fits but that ordinary code fills
//! with SQL: a whole condition, select list or sort list.
use super::words;
use sqlparser::tokenizer::Token;

/// What can follow a whole condition.
const AFTER_CONDITION: &[&str] = &[
    "and",
    "cross",
    "do",
    "except",
    "fetch",
    "for",
    "full",
    "group",
    "having",
    "inner",
    "intersect",
    "join",
    "left",
    "limit",
    "natural",
    "offset",
    "on",
    "or",
    "order",
    "returning",
    "right",
    "union",
    "when",
    "where",
    "window",
];
/// What can follow a whole sort or grouping list.
const AFTER_SORT: &[&str] = &[
    "asc",
    "desc",
    "except",
    "fetch",
    "for",
    "having",
    "intersect",
    "limit",
    "offset",
    "order",
    "union",
    "window",
];
/// Words that continue a query, so a value before them may be that query.
const CONTINUES: &[&str] = &[
    "and",
    "cross",
    "except",
    "fetch",
    "for",
    "full",
    "group",
    "having",
    "inner",
    "intersect",
    "join",
    "left",
    "limit",
    "natural",
    "offset",
    "on",
    "or",
    "order",
    "returning",
    "right",
    "union",
    "where",
    "window",
];
/// Words that only continue the start of a whole statement: inside
/// parentheses, `FROM` and `SET` follow a value, as in `extract(x FROM y)`.
const CONTINUES_STATEMENT: &[&str] = &["from", "set", "values"];

/// Whether nothing comes before and the text after continues a query.
pub(super) fn leads_known(before: &str, after: &str) -> bool {
    let starts = matches!(words(before).0.last(), None | Some(Token::SemiColon));
    starts
        && words(after).0.first().is_some_and(|next| {
            (CONTINUES.iter().chain(CONTINUES_STATEMENT)).any(|word| is(next, word))
        })
}

/// Whether the interpolation starts a query and the text continues it.
pub(super) fn leads_query(before: &str, after: &str) -> bool {
    let (before, inside_quotes) = words(before);
    let after = words(after).0;
    let Some(next) = after.first().filter(|_| !inside_quotes) else {
        return false;
    };
    let follows = |list: &[&str]| list.iter().any(|word| is(next, word));
    let mut rest = before.as_slice();
    if let Some((last, head)) = rest.split_last() {
        if is(last, "all") {
            rest = head;
        }
    }
    match rest.last() {
        None | Some(Token::SemiColon) => follows(CONTINUES) || follows(CONTINUES_STATEMENT),
        Some(Token::LParen) => follows(CONTINUES),
        Some(token) => {
            ["union", "intersect", "except"]
                .iter()
                .any(|word| is(token, word))
                && (follows(CONTINUES) || follows(CONTINUES_STATEMENT))
        }
    }
}

/// Whether the interpolation between `before` and `after` is a whole clause.
pub(super) fn is_clause(before: &str, after: &str) -> bool {
    let (mut before, inside_quotes) = words(before);
    if inside_quotes {
        return false;
    }
    while before.last() == Some(&Token::LParen) {
        before.pop();
    }
    let after = words(after).0;
    let ends = |followers: &[&str]| match after.first() {
        None | Some(Token::RParen | Token::SemiColon) => true,
        Some(token) => followers.iter().any(|word| is(token, word)),
    };
    let Some((last, rest)) = before.split_last() else {
        return false;
    };
    let previous = |word| rest.last().is_some_and(|token| is(token, word));
    match keyword(last).as_deref() {
        Some("where" | "or" | "having") => ends(AFTER_CONDITION),
        Some("and") => !closes_between(rest) && ends(AFTER_CONDITION),
        Some("not") => !previous("is") && ends(AFTER_CONDITION),
        Some("on") => !previous("distinct") && ends(AFTER_CONDITION),
        Some("by") => ends(AFTER_SORT) || after.first() == Some(&Token::Comma),
        Some("select" | "distinct") => after.first().is_some_and(|token| is(token, "from")),
        _ => false,
    }
}

fn keyword(token: &Token) -> Option<String> {
    match token {
        Token::Word(word) if word.quote_style.is_none() => Some(word.value.to_ascii_lowercase()),
        _ => None,
    }
}

fn is(token: &Token, expected: &str) -> bool {
    keyword(token).is_some_and(|word| word == expected)
}

/// Whether an `and` here is the one of `x BETWEEN a AND b`.
fn closes_between(before: &[Token]) -> bool {
    before
        .iter()
        .rev()
        .filter_map(keyword)
        .find(|word| matches!(word.as_str(), "and" | "between" | "or" | "where"))
        .is_some_and(|word| word == "between")
}
