use sqlparser::dialect::{Dialect, PostgreSqlDialect};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer};

#[derive(Debug)]
struct RawPostgresDialect;

impl Dialect for RawPostgresDialect {
    fn is_delimited_identifier_start(&self, character: char) -> bool {
        character == '"'
    }
    fn is_identifier_start(&self, character: char) -> bool {
        character.is_alphabetic() || character == '_' || !character.is_ascii()
    }
    fn is_identifier_part(&self, character: char) -> bool {
        character.is_alphanumeric() || matches!(character, '$' | '_') || !character.is_ascii()
    }
    fn supports_nested_comments(&self) -> bool {
        true
    }
    fn supports_string_escape_constant(&self) -> bool {
        true
    }
}

struct RawUnicodeLiteral {
    start_line: u64,
    start_column: u64,
    end: Location,
    content_start: usize,
    content_end: usize,
    content: String,
    escape: Option<char>,
}

pub(super) fn tokenize(sql: &str) -> Vec<Token> {
    tokenize_with_location(sql, false)
        .into_iter()
        .map(|token| token.token)
        .collect()
}

pub(crate) fn tokenize_raw_unicode(sql: &str) -> Vec<TokenWithSpan> {
    tokenize_with_location(sql, true)
}

pub(super) fn tokenize_fingerprint_literals(sql: &str) -> Vec<TokenWithSpan> {
    tokenize_located(sql, true, false)
}

pub(crate) fn tokenize_escape_continuations(sql: &str, raw_literals: bool) -> Vec<TokenWithSpan> {
    let prepared = super::source_escape::prepare(sql, true);
    let mut tokens = tokenize_with_location(&prepared.sql, raw_literals);
    prepared.restore(&mut tokens);
    if !raw_literals {
        crate::source::adjacent_strings::prepare_procedural(&mut tokens);
    }
    tokens
}

pub(super) fn tokenize_with_location(sql: &str, raw_unicode: bool) -> Vec<TokenWithSpan> {
    tokenize_located(sql, raw_unicode, true)
}

fn tokenize_located(sql: &str, raw_unicode: bool, unescape: bool) -> Vec<TokenWithSpan> {
    let Some((masked, literals, continuations)) = mask_literals(sql, raw_unicode) else {
        return Vec::new();
    };
    let Ok(mut tokens) = super::operator_boundary::tokenize_located_with_unescape(
        &PostgreSqlDialect {},
        &masked,
        unescape,
    ) else {
        return Vec::new();
    };
    if !continuations.is_empty() {
        tokens.retain(|token| {
            !continuations.contains(&(token.span.start.line, token.span.start.column))
        });
    }
    for token in &mut tokens {
        let Some(literal) = literals.iter().find(|literal| {
            token.span.start.line == literal.start_line
                && token.span.start.column == literal.start_column
        }) else {
            continue;
        };
        if matches!(token.token, Token::UnicodeStringLiteral(_)) {
            token.token = if raw_unicode {
                Token::UnicodeStringLiteral(literal.content.clone())
            } else if let Some(escape) = literal.escape {
                let Some(content) = decode_unicode_string(&literal.content, escape) else {
                    return Vec::new();
                };
                Token::UnicodeStringLiteral(content)
            } else {
                Token::LBrace
            };
            token.span.end = literal.end;
        }
    }
    tokens
}

type ContinuationLocations = std::collections::HashSet<(u64, u64)>;

fn mask_literals(
    sql: &str,
    raw_unicode: bool,
) -> Option<(String, Vec<RawUnicodeLiteral>, ContinuationLocations)> {
    let tokens = Tokenizer::new(&RawPostgresDialect, sql)
        .with_unescape(false)
        .tokenize_with_location()
        .ok()?;
    let mut literals = Vec::new();
    let mut continuations = ContinuationLocations::new();
    for (index, window) in tokens.windows(3).enumerate() {
        let prefix = &window[0];
        let ampersand = &window[1];
        let literal = &window[2];
        if !word(prefix, "U")
            || !matches!(ampersand.token, Token::Ampersand)
            || prefix.span.end != ampersand.span.start
            || ampersand.span.end != literal.span.start
        {
            continue;
        }
        let Token::SingleQuotedString(content) = &literal.token else {
            continue;
        };
        let content_start =
            location_offset(sql, literal.span.start.line, literal.span.start.column)? + 1;
        let content_end = location_offset(sql, literal.span.end.line, literal.span.end.column)? - 1;
        let escape = match super::unicode_decode::escape_after(&tokens, index + 3) {
            super::unicode_decode::EscapeClause::Valid(escape) => Some(escape),
            super::unicode_decode::EscapeClause::Absent => Some('\\'),
            super::unicode_decode::EscapeClause::Malformed => raw_unicode.then_some('\\'),
        };
        let mut content = content.clone();
        let mut end = literal.span.end;
        if !raw_unicode && escape.is_some() {
            let mut gap_start = index + 3;
            for (at, next) in super::unicode_decode::continuations(&tokens, index + 3) {
                content.push_str(next);
                end = tokens[at].span.end;
                continuations.extend(tokens[gap_start..=at].iter().map(|token| {
                    let start = token.span.start;
                    (start.line, start.column)
                }));
                gap_start = at + 1;
            }
        }
        literals.push(RawUnicodeLiteral {
            start_line: prefix.span.start.line,
            start_column: prefix.span.start.column,
            end,
            content_start,
            content_end,
            content,
            escape,
        });
    }
    let mut masked = sql.to_owned();
    for literal in literals.iter().rev() {
        let replacement = sql
            .get(literal.content_start..literal.content_end)?
            .chars()
            .map(|character| match character {
                '\n' | '\r' | '\'' => character,
                _ => 'a',
            })
            .collect::<String>();
        masked.replace_range(literal.content_start..literal.content_end, &replacement);
    }
    Some((masked, literals, continuations))
}

fn word(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

pub(super) fn location_offset(sql: &str, line: u64, column: u64) -> Option<usize> {
    let line_start = sql
        .split_inclusive('\n')
        .take(line.saturating_sub(1) as usize)
        .map(str::len)
        .sum::<usize>();
    let current_line = sql.get(line_start..)?.split('\n').next()?;
    let column_offset = current_line
        .char_indices()
        .nth(column.saturating_sub(1) as usize)
        .map_or(current_line.len(), |(offset, _)| offset);
    Some(line_start + column_offset)
}

pub(crate) fn decode_unicode_string(value: &str, escape: char) -> Option<String> {
    super::unicode_decode::decode(value, escape, true).filter(|decoded| !decoded.contains('\0'))
}

pub(crate) fn decode_unicode_escapes(
    value: &str,
    escape: char,
    emit: impl FnMut(usize, char),
) -> Option<String> {
    super::unicode_decode::decode_with_positions(value, escape, false, emit)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
