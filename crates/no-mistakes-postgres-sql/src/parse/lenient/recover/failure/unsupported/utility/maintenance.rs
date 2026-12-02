use super::{boolean, columns, number, string_value, token, Cursor, Token};

pub(super) fn valid(cursor: &mut Cursor<'_>) -> bool {
    if cursor.word("REINDEX") {
        return reindex(cursor);
    }
    if cursor.word("VACUUM") {
        return vacuum(cursor);
    }
    if !cursor.word("CLUSTER") {
        return false;
    }
    let options = token(cursor, Token::LParen);
    if options {
        if !cursor.word("VERBOSE") {
            return false;
        }
        boolean(cursor);
        if !token(cursor, Token::RParen) {
            return false;
        }
    } else {
        cursor.word("VERBOSE");
    }
    if cursor.at == cursor.tokens.len() {
        return true;
    }
    cursor.name()
        && if cursor.word("ON") {
            !options && cursor.name()
        } else {
            !cursor.word("USING") || cursor.name()
        }
}

fn reindex(cursor: &mut Cursor<'_>) -> bool {
    if token(cursor, Token::LParen) {
        loop {
            if cursor.word("TABLESPACE") {
                if !cursor.identifier() {
                    return false;
                }
            } else if cursor.word("CONCURRENTLY") || cursor.word("VERBOSE") {
                boolean(cursor);
            } else {
                return false;
            }
            if !cursor.comma() {
                break;
            }
        }
        if !token(cursor, Token::RParen) {
            return false;
        }
    }
    let optional = cursor.word("SYSTEM") || cursor.word("DATABASE");
    if !optional && !(cursor.word("INDEX") || cursor.word("TABLE") || cursor.word("SCHEMA")) {
        return false;
    }
    cursor.word("CONCURRENTLY");
    optional && cursor.at == cursor.tokens.len() || cursor.name()
}

fn vacuum(cursor: &mut Cursor<'_>) -> bool {
    if token(cursor, Token::LParen) {
        loop {
            if vacuum_option(cursor, "parallel") {
                if !number(cursor, true) {
                    return false;
                }
            } else if vacuum_option(cursor, "buffer_usage_limit") {
                if !(number(cursor, true) || buffer_limit(cursor)) {
                    return false;
                }
            } else if vacuum_option(cursor, "index_cleanup") {
                if !(cursor.word("AUTO") || quoted_value(cursor, &["auto"])) {
                    vacuum_boolean(cursor);
                }
            } else if cursor.word("ANALYSE")
                || [
                    "full",
                    "freeze",
                    "verbose",
                    "analyze",
                    "disable_page_skipping",
                    "skip_locked",
                    "process_main",
                    "process_toast",
                    "truncate",
                    "skip_database_stats",
                    "only_database_stats",
                ]
                .iter()
                .any(|name| vacuum_option(cursor, name))
            {
                vacuum_boolean(cursor);
            } else {
                return false;
            }
            if !cursor.comma() {
                break;
            }
        }
        if !token(cursor, Token::RParen) {
            return false;
        }
    } else {
        for option in ["FULL", "FREEZE", "VERBOSE"] {
            cursor.word(option);
        }
        if !cursor.word("ANALYZE") {
            cursor.word("ANALYSE");
        }
    }
    if cursor.at == cursor.tokens.len() {
        return true;
    }
    loop {
        if !vacuum_relation(cursor) {
            return false;
        }
        if matches!(cursor.tokens.get(cursor.at), Some(Token::LParen)) && !columns(cursor) {
            return false;
        }
        if !cursor.comma() {
            return true;
        }
    }
}

fn vacuum_option(cursor: &mut Cursor<'_>, name: &str) -> bool {
    if cursor.word(name) {
        return true;
    }
    let matched = matches!(cursor.tokens.get(cursor.at), Some(Token::Word(word))
        if word.quote_style == Some('"') && word.value == name);
    cursor.at += usize::from(matched);
    matched
}

fn vacuum_relation(cursor: &mut Cursor<'_>) -> bool {
    if cursor.word("ONLY") {
        let parenthesized = token(cursor, Token::LParen);
        return cursor.name() && (!parenthesized || token(cursor, Token::RParen));
    }
    if !cursor.name() {
        return false;
    }
    token(cursor, Token::Mul);
    true
}

fn buffer_limit(cursor: &mut Cursor<'_>) -> bool {
    let matched = cursor
        .tokens
        .get(cursor.at)
        .and_then(|token| option_string(token))
        .is_some();
    cursor.at += usize::from(matched);
    matched
}

fn vacuum_boolean(cursor: &mut Cursor<'_>) {
    if !boolean(cursor) {
        quoted_value(cursor, &["true", "false", "on", "off"]);
    }
}

fn quoted_value(cursor: &mut Cursor<'_>, accepted: &[&str]) -> bool {
    let value = cursor
        .tokens
        .get(cursor.at)
        .and_then(|token| option_string(token));
    let matched =
        value.is_some_and(|value| accepted.iter().any(|word| value.eq_ignore_ascii_case(word)));
    cursor.at += usize::from(matched);
    matched
}

fn option_string(token: &Token) -> Option<&str> {
    match token {
        Token::Word(word) if word.quote_style == Some('"') => Some(word.value.as_str()),
        token => string_value(token),
    }
}
