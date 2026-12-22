use super::StatementSlice;
use sqlparser::ast::{Ident, ObjectNamePart, Reset, ResetStatement};
use sqlparser::tokenizer::Token;

/// One-word PostgreSQL runtime configuration parameters (no `_` or `.`),
/// from PostgreSQL's `postgres --describe-config` (Chapter 19), plus `role` and
/// `seed`, which `SET` documents but `--describe-config` hides.
const POSTGRES_ONE_WORD_SETTINGS: &[&str] = &[
    "autovacuum",
    "bonjour",
    "datestyle",
    "fsync",
    "geqo",
    "intervalstyle",
    "jit",
    "port",
    "role",
    "seed",
    "ssl",
    "timezone",
    "xmlbinary",
    "xmloption",
];

pub(super) fn is_valid_postgres_show(variable: &[Ident], slice: &StatementSlice<'_>) -> bool {
    let tokens: Vec<&Token> = slice.code_tokens().collect();
    if variable.is_empty() || tokens.len() < 2 {
        return false;
    }
    match tokens.as_slice() {
        [Token::Word(_), Token::Word(name)] if variable.len() == 1 => {
            is_setting_word(&name.value, slice)
        }
        [Token::Word(_), Token::Word(a), Token::Period, Token::Word(b)]
            if variable.len() == 2 && !a.value.is_empty() && !b.value.is_empty() =>
        {
            true
        }
        [Token::Word(_), Token::Word(a), Token::Word(b)] => {
            a.value.eq_ignore_ascii_case("time") && b.value.eq_ignore_ascii_case("zone")
        }
        [Token::Word(_), Token::Word(a), Token::Word(b), Token::Word(c)] => {
            a.value.eq_ignore_ascii_case("transaction")
                && b.value.eq_ignore_ascii_case("isolation")
                && c.value.eq_ignore_ascii_case("level")
        }
        _ => false,
    }
}

pub(super) fn is_valid_postgres_reset(reset: &ResetStatement, slice: &StatementSlice<'_>) -> bool {
    match &reset.reset {
        Reset::ALL | Reset::SessionAuthorization => true,
        Reset::ConfigurationParameter(obj) => {
            obj.0.len() >= 2
                || obj.0.first().is_some_and(|part| {
                    matches!(part, ObjectNamePart::Identifier(ident) if is_setting_word(&ident.value, slice))
                })
        }
    }
}

fn is_setting_word(name: &str, slice: &StatementSlice<'_>) -> bool {
    if name.starts_with("__nm_hole_") {
        return slice.bare_two_word_has_sql_signal();
    }
    name.contains('_')
        || name.contains('.')
        || name.eq_ignore_ascii_case("all")
        || POSTGRES_ONE_WORD_SETTINGS
            .iter()
            .any(|setting| name.eq_ignore_ascii_case(setting))
}
