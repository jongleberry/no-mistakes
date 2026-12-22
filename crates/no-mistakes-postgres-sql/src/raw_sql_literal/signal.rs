//! The one rule that separates SQL from prose the parser also accepts.
//!
//! A statement made only of bare words and numbers is prose unless it shows a
//! sign of SQL. A lowercase command phrase such as `delete from` is a sign; the
//! same words with a capitalized first word read as a UI label.
use super::settings::is_one_word_setting;
use super::{is_uppercase_ascii, StatementSlice};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};

pub(super) fn has_sql_signal(slice: &StatementSlice<'_>) -> bool {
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
    let has = |clauses: &[&str]| rest.iter().any(|w| clauses.contains(w));
    match verb {
        // A second `select` is a set operation, `case` ... `end` an expression.
        "select" => {
            has(&["from", "select"])
                || (has(&["case"]) && rest.ends_with(&["end"]))
                || is_literal_select(rest)
        }
        "table" => has(&["order", "limit"]),
        "delete" => next == "from",
        "insert" | "merge" => next == "into",
        "copy" => rest
            .windows(2)
            .any(|pair| matches!(pair[0], "from" | "to") && matches!(pair[1], "stdin" | "stdout")),
        "truncate" => {
            matches!(next, "table" | "only") || has(&["cascade", "restrict", "restart", "continue"])
        }
        "lock" => next == "table" || has(&["mode", "nowait"]),
        "release" => next == "savepoint",
        "deallocate" => next == "prepare",
        "vacuum" => matches!(next, "full" | "freeze" | "verbose"),
        "analyze" => matches!(next, "table" | "verbose"),
        "create" | "drop" | "alter" => rest.iter().take(4).any(|w| is_object_kind(w)),
        "begin" | "start" | "commit" | "rollback" | "end" | "abort" => matches!(
            next,
            "transaction" | "work" | "isolation" | "read" | "deferrable" | "not" | "and" | "to"
        ),
        "set" => {
            matches!(
                next,
                "local" | "session" | "role" | "constraints" | "transaction" | "time"
            ) || is_one_word_setting(next)
        }
        // The parameter is already checked; an unknown template value is not one.
        "show" | "reset" => !next.starts_with("__nm_hole_"),
        "grant" => rest.contains(&"to"),
        "revoke" => rest.contains(&"from"),
        "comment" => next == "on",
        "refresh" => next == "materialized",
        "fetch" => rest.contains(&"from") || rest.contains(&"in"),
        "prepare" | "declare" => rest.contains(&"select"),
        _ => false,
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
