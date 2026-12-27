//! The one rule that separates SQL from prose the parser also accepts.
//!
//! A statement made only of bare words and numbers is prose unless it shows a
//! sign of SQL. A lowercase command phrase such as `delete from` is a sign; the
//! same words with a capitalized first word read as a UI label.
use super::settings::is_one_word_setting;
use super::{is_uppercase_ascii, StatementSlice};
use sqlparser::ast::{SetExpr, Statement};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};

pub(super) fn has_sql_signal(stmt: &Statement, slice: &StatementSlice<'_>) -> bool {
    let fromless = matches!(stmt, Statement::Query(query)
        if matches!(query.body.as_ref(), SetExpr::Select(select) if select.from.is_empty()));
    has_command_signal(slice, fromless)
}

pub(super) fn has_command_signal(slice: &StatementSlice<'_>, fromless: bool) -> bool {
    if slice.terminated || slice.has_comment {
        return true;
    }
    let mut words = Vec::new();
    for (idx, token) in slice.tokens.iter().enumerate() {
        match &token.token {
            Token::Whitespace(_) | Token::EOF => {}
            Token::Word(word) if is_marked_word(word) => return true,
            Token::Word(word) => words.push(word.value.as_str()),
            Token::Number(number, _) => words.push(number.as_str()),
            Token::LParen | Token::RParen | Token::Ampersand
                if fromless
                    && words.first().is_some_and(|word| {
                        word.starts_with('S') && word.eq_ignore_ascii_case("select")
                    }) => {}
            // `e-mail` and `date/time` are one word of prose.
            Token::Minus | Token::Div if joins_words(slice, idx) => {}
            _ => return true,
        }
    }
    words
        .first()
        .is_some_and(|first| !first.bytes().any(|b| b.is_ascii_uppercase()))
        && is_command_phrase(&words)
}

/// A quoted word, an uppercase keyword, or a name with `_`.
fn is_marked_word(word: &Word) -> bool {
    word.quote_style.is_some()
        || (word.keyword != Keyword::NoKeyword
            && word.value.len() > 1
            && is_uppercase_ascii(&word.value))
        // The `_` of a synthetic template or concatenation hole does not count.
        || word
            .value
            .split("__nm_hole_")
            .any(|part| part.contains('_'))
}

fn joins_words(slice: &StatementSlice<'_>, idx: usize) -> bool {
    let token = |idx: usize| slice.tokens.get(idx).map(|t| &t.token);
    matches!(idx.checked_sub(1).and_then(token), Some(Token::Word(_)))
        && matches!(token(idx + 1), Some(Token::Word(_) | Token::Number(..)))
}

/// Whether words alone form a command that PostgreSQL has and labels rarely do.
fn is_command_phrase(words: &[&str]) -> bool {
    let mut words: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
    if words.first().is_some_and(|w| w == "explain") {
        words.remove(0);
        while words
            .first()
            .is_some_and(|w| w == "analyze" || w == "verbose")
        {
            words.remove(0);
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let verb = words.first().copied().unwrap_or_default();
    let rest = words.get(1..).unwrap_or_default();
    let next = rest.first().copied().unwrap_or_default();
    if second_words(verb).contains(&next) {
        return true;
    }
    let has = |clauses: &[&str]| rest.iter().any(|w| clauses.contains(w));
    match verb {
        // A second `select` is a set operation, `case` ... `end` an expression.
        "select" => {
            has(&["from", "select"])
                || (has(&["case"]) && rest.ends_with(&["end"]))
                || is_literal_select(rest)
        }
        "table" => has(&["order", "limit"]),
        "copy" => rest
            .windows(2)
            .any(|pair| matches!(pair[0], "from" | "to") && matches!(pair[1], "stdin" | "stdout")),
        "truncate" => has(&["cascade", "restrict", "restart", "continue"]),
        "lock" => has(&["mode", "nowait"]),
        "create" | "drop" | "alter" => rest.iter().take(4).any(|w| is_object_kind(w)),
        "set" => is_one_word_setting(next),
        // The parameter is already checked; an unknown template value is not one.
        "show" | "reset" => !next.starts_with("__nm_hole_"),
        "grant" => has(&["to"]),
        "revoke" => has(&["from"]),
        "fetch" => has(&["from", "in"]),
        "prepare" | "declare" => has(&["select"]),
        _ => false,
    }
}

/// The words that make a command phrase when they directly follow `verb`.
fn second_words(verb: &str) -> &'static [&'static str] {
    match verb {
        "delete" => &["from"],
        "insert" | "merge" => &["into"],
        "truncate" => &["table", "only"],
        "lock" => &["table"],
        "release" => &["savepoint"],
        "deallocate" => &["prepare"],
        "vacuum" => &["full", "freeze", "verbose", "analyze", "analyse"],
        "analyze" => &["table", "verbose"],
        "begin" | "start" | "commit" | "rollback" | "end" | "abort" => &[
            "transaction",
            "work",
            "isolation",
            "read",
            "deferrable",
            "not",
            "and",
            "to",
        ],
        "set" => &[
            "local",
            "session",
            "role",
            "constraints",
            "transaction",
            "time",
        ],
        "comment" => &["on"],
        "refresh" => &["materialized"],
        _ => &[],
    }
}

fn is_literal_select(rest: &[&str]) -> bool {
    let is_literal =
        |w: &str| matches!(w, "true" | "false" | "null") || w.bytes().all(|b| b.is_ascii_digit());
    match rest {
        [value] => is_literal(value),
        [value, "as", _] => is_literal(value),
        _ => false,
    }
}

fn is_object_kind(word: &str) -> bool {
    matches!(
        word,
        "database"
            | "domain"
            | "extension"
            | "function"
            | "index"
            | "policy"
            | "procedure"
            | "role"
            | "schema"
            | "sequence"
            | "server"
            | "table"
            | "trigger"
            | "type"
            | "user"
            | "view"
    )
}
