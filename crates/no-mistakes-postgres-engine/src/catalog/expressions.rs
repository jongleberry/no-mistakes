use super::CanonicalOrderKey;
use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions;
use regex::Regex;
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::ops::ControlFlow;
use std::sync::OnceLock;

pub fn order_prefix_matches(
    actual: &[CanonicalOrderKey],
    expected: &[CanonicalOrderKey],
    ignore_qualifiers: bool,
) -> bool {
    actual.len() >= expected.len()
        && actual.iter().zip(expected).all(|(actual, expected)| {
            expression_matches(&actual.expression, &expected.expression, ignore_qualifiers)
                && actual.ascending == expected.ascending
                && actual.nulls_first == expected.nulls_first
        })
}
pub(super) fn order_prefix_matches_for_qualifiers(
    actual: &[CanonicalOrderKey],
    expected: &[CanonicalOrderKey],
    qualifiers: &[String],
) -> bool {
    actual.len() >= expected.len()
        && actual.iter().zip(expected).all(|(actual, expected)| {
            qualifiers_are_allowed(&actual.expression, qualifiers)
                && expression_matches(&actual.expression, &expected.expression, true)
                && actual.ascending == expected.ascending
                && actual.nulls_first == expected.nulls_first
        })
}
// Drop only a leading run of key columns pinned to one bound value. A later pin
// stays in the prefix, and an empty remainder needs no ORDER BY key.
pub(super) fn order_prefix_matches_skipping_pinned(
    actual: &[CanonicalOrderKey],
    expected: &[CanonicalOrderKey],
    qualifiers: &[String],
    pinned: &[String],
) -> bool {
    let pinned_count = pinned_prefix_len(expected, pinned);
    (0..=pinned_count)
        .any(|skip| order_prefix_matches_for_qualifiers(actual, &expected[skip..], qualifiers))
}
fn pinned_prefix_len(keys: &[CanonicalOrderKey], pinned: &[String]) -> usize {
    keys.iter()
        .position(|key| !key_column_is_pinned(key, pinned))
        .unwrap_or(keys.len())
}
fn key_column_is_pinned(key: &CanonicalOrderKey, pinned: &[String]) -> bool {
    super::names::plain_column(&key.expression).is_some_and(|column| pinned.contains(&column))
}
pub fn expression_matches(left: &str, right: &str, ignore_qualifiers: bool) -> bool {
    let left = normalize_expression(left);
    let right = normalize_expression(right);
    if ignore_qualifiers {
        strip_qualifiers(&left) == strip_qualifiers(&right)
    } else {
        left == right
    }
}
pub fn normalize_expression(expression: &str) -> String {
    let separated = no_mistakes_postgres_sql::separate_trailing_sign_operators(expression);
    parse_postgres_expression(&separated)
        .map(|expression| {
            normalize_sql_display(&super::nesting::strip_redundant_nesting(expression).to_string())
        })
        .unwrap_or_else(|| normalize_sql_display(&separated))
}
pub use no_mistakes_postgres_sql::parse_postgres_expression;
fn normalize_sql_display(sql: &str) -> String {
    if sql.contains('$') {
        let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql)
            .with_unescape(false)
            .tokenize()
        else {
            return sql.to_owned();
        };
        if tokens
            .iter()
            .any(|token| matches!(token, Token::DollarQuotedString(_)))
        {
            // A dollar-quoted token can contain SQL punctuation, whitespace, and quotes.
            return tokens
                .into_iter()
                .filter_map(|token| match token {
                    Token::Whitespace(_) => None,
                    Token::Word(word) if word.quote_style.is_none() => {
                        Some(word.value.to_lowercase())
                    }
                    literal_or_symbol => Some(literal_or_symbol.to_string()),
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
    }
    let mut normalized = String::with_capacity(sql.len());
    let mut quote = None;
    let mut pending_space = false;
    let mut characters = sql.chars().peekable();
    while let Some(character) = characters.next() {
        match quote {
            Some(delimiter) if character == delimiter => {
                normalized.push(character);
                if characters.peek() == Some(&delimiter) {
                    normalized.push(characters.next().expect("peeked quote"));
                } else {
                    quote = None;
                }
            }
            Some(_) => normalized.push(character),
            None if character.is_whitespace() => {
                pending_space = true;
            }
            None if character == '\'' || character == '"' => {
                pending_space = false;
                quote = Some(character);
                normalized.push(character);
            }
            None => {
                if pending_space
                    && normalized
                        .chars()
                        .last()
                        .is_some_and(|prev| needs_token_space(prev, character))
                {
                    normalized.push(' ');
                }
                pending_space = false;
                normalized.extend(character.to_lowercase());
            }
        }
    }
    normalized
}
fn needs_token_space(prev: char, next: char) -> bool {
    (is_word_char(prev) && is_word_char(next))
        || (is_operator_char(prev) && is_operator_char(next))
        || matches!((prev, next), (':', ':') | (':', '=') | ('.', '.'))
}
fn is_operator_char(character: char) -> bool {
    matches!(
        character,
        '+' | '-'
            | '*'
            | '/'
            | '<'
            | '='
            | '>'
            | '~'
            | '!'
            | '@'
            | '#'
            | '%'
            | '^'
            | '&'
            | '|'
            | '`'
            | '?'
    )
}
fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '$')
}
fn strip_qualifiers(expression: &str) -> String {
    static QUALIFIED_IDENTIFIER: OnceLock<Regex> = OnceLock::new();
    QUALIFIED_IDENTIFIER
        .get_or_init(|| {
            Regex::new(r"(?:[a-z_][a-z0-9_]*\.)+([a-z_][a-z0-9_]*)").expect("valid qualifier regex")
        })
        .replace_all(expression, "$1")
        .into_owned()
}
fn qualifiers_are_allowed(expression: &str, qualifiers: &[String]) -> bool {
    let Some(expression) = parse_postgres_expression(expression) else {
        return false;
    };
    visit_expressions(&expression, |expression| {
        let Expr::CompoundIdentifier(parts) = expression else {
            return ControlFlow::Continue(());
        };
        let qualifier = parts[..parts.len().saturating_sub(1)]
            .iter()
            .map(|part| part.to_string())
            .collect::<Vec<_>>()
            .join(".");
        if qualifiers.iter().any(|candidate| {
            super::names::normalize_table_name(candidate)
                == super::names::normalize_table_name(&qualifier)
        }) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    })
    .is_continue()
}
