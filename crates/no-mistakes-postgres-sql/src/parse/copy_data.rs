use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn is_copy_stdin(sql: &str) -> bool {
    let tokens = super::unicode::tokenize_raw_unicode(sql);
    is_copy_stdin_tokens(&tokens)
}

pub(super) fn is_copy_stdin_tokens(tokens: &[TokenWithSpan]) -> bool {
    let mut tokens = tokens
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_)));
    if !matches!(tokens.next().map(|t| &t.token), Some(Token::Word(word)) if word.quote_style.is_none() && word.keyword == Keyword::COPY)
    {
        return false;
    }
    let mut depth = 0usize;
    let mut from = false;
    for token in tokens {
        match &token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Word(word) if depth == 0 => {
                if from && word.keyword == Keyword::STDIN {
                    return true;
                }
                from = word.keyword == Keyword::FROM;
            }
            _ => from = false,
        }
    }
    false
}

pub(super) fn payload_end(sql: &str, start: usize) -> (usize, usize) {
    let mut at = start;
    for line in sql[start..].split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "\\." {
            return (at, at + line.len());
        }
        at += line.len();
    }
    (sql.len(), sql.len())
}

/// PostgreSQL 17.6+/18 `pg_dump` wraps output in psql `\restrict` / `\unrestrict`
/// meta-commands that are not SQL tokens. Blank the directive line while keeping `\n`.
pub(super) fn psql_restrict_end(bytes: &[u8], index: usize) -> Option<usize> {
    let rest = bytes.get(index..)?;
    let prefix = if rest.starts_with(b"\\restrict") {
        9
    } else if rest.starts_with(b"\\unrestrict") {
        11
    } else {
        return None;
    };
    if rest.get(prefix).is_some_and(|b| !b.is_ascii_whitespace()) {
        return None;
    }
    let args = &rest[prefix..];
    let end = args
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(args.len());
    let line = &args[..end];
    let key = line
        .split(|byte| byte.is_ascii_whitespace())
        .find(|word| !word.is_empty())?;
    if !key.iter().all(u8::is_ascii_alphanumeric) {
        return None;
    }
    let delimiter = (prefix == 9)
        .then(|| line.windows(2).position(|pair| pair == b"\\\\"))
        .flatten();
    Some(index + prefix + delimiter.map_or(end, |offset| offset + 2))
}
