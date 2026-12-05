use super::{boolean, columns, number, take_string, token, Cursor, Token};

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
        return cursor.relation() && (!parenthesized || token(cursor, Token::RParen));
    }
    if !cursor.relation() {
        return false;
    }
    token(cursor, Token::Mul);
    true
}

fn buffer_limit(cursor: &mut Cursor<'_>) -> bool {
    if option_string(cursor).is_some() {
        return true;
    }
    let start = cursor.at;
    if !token(cursor, Token::Minus) {
        token(cursor, Token::Plus);
    }
    if matches!(cursor.tokens.get(cursor.at), Some(Token::Number(value, false))
        if value.bytes().any(|byte| byte.is_ascii_digit())
            && value.bytes().all(|byte| {
                byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-')
            })
            && value.parse::<f64>().is_ok())
    {
        cursor.at += 1;
        true
    } else {
        cursor.at = start;
        false
    }
}

fn vacuum_boolean(cursor: &mut Cursor<'_>) {
    if !boolean(cursor) {
        quoted_value(cursor, &["true", "false", "on", "off"]);
    }
}

fn quoted_value(cursor: &mut Cursor<'_>, accepted: &[&str]) -> bool {
    let start = cursor.at;
    let matched = option_string(cursor)
        .is_some_and(|value| accepted.iter().any(|word| value.eq_ignore_ascii_case(word)));
    if !matched {
        cursor.at = start;
    }
    matched
}

fn option_string<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    if let Some(Token::Word(word)) = cursor.tokens.get(cursor.at) {
        if word.quote_style == Some('"') && !word.value.is_empty() {
            cursor.at += 1;
            return Some(word.value.as_str());
        }
    }
    take_string(cursor)
}
