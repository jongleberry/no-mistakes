use crate::parse::unicode::{decode_unicode_string, location_offset};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer};

pub(super) struct Body {
    pub(super) start: Location,
    pub(super) sql: String,
    origins: Vec<(usize, usize)>,
}

impl Body {
    pub(super) fn source_line(&self, line: usize, column: usize) -> usize {
        let mut offset = 0;
        for text in self.sql.split_inclusive('\n').take(line.saturating_sub(1)) {
            offset += text.chars().count();
        }
        offset += column.saturating_sub(1);
        let index = self.origins.partition_point(|origin| origin.0 <= offset);
        self.origins[index - 1].1
    }

    fn append(&mut self, token: &TokenWithSpan, value: &str, source_lines: &[&str], escape: char) {
        let line = token.span.start.line as usize;
        let offset = self.sql.chars().count();
        self.origins.push((offset, line));
        let line_offsets = physical_line_offsets(token, value, source_lines, escape);
        self.origins.extend(
            line_offsets
                .into_iter()
                .enumerate()
                .map(|(index, position)| (offset + position, line + index + 1)),
        );
        self.sql.push_str(value);
    }
}

fn quoted(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        _ => None,
    }
}

pub(super) fn combine(
    tokens: &mut Vec<TokenWithSpan>,
    source: &str,
    source_lines: &[&str],
) -> Vec<Body> {
    let mut bodies = Vec::new();
    let mut input = std::mem::take(tokens).into_iter().peekable();
    while let Some(mut token) = input.next() {
        let mut body = Body {
            start: token.span.start,
            sql: String::new(),
            origins: Vec::new(),
        };
        if let Some(value) = quoted(&token.token) {
            let custom;
            let (value, escape) = if let Some(clause) = input.next_if(|next| {
                matches!(token.token, Token::UnicodeStringLiteral(_))
                    && super::keyword_of(&next.token) == Some(Keyword::UESCAPE)
            }) {
                let Some((value, character)) = input.peek().and_then(|next| {
                    let character = escape_character(&next.token)?;
                    Some((decode_custom_literal(source, &token, character)?, character))
                }) else {
                    tokens.extend([token, clause]);
                    continue;
                };
                input.next();
                custom = value;
                (custom.as_str(), character)
            } else {
                (value, '\\')
            };
            body.append(&token, value, source_lines, escape);
            while let Some(next) = input
                .peek()
                .filter(|next| next.span.start.line > token.span.end.line)
            {
                let Token::SingleQuotedString(fragment) = &next.token else {
                    break;
                };
                body.append(next, fragment, source_lines, '\\');
                token.span.end = next.span.end;
                input.next();
            }
            token.token = Token::SingleQuotedString(body.sql.clone());
            bodies.push(body);
        } else if let Token::DollarQuotedString(value) = &token.token {
            body.append(&token, &value.value, source_lines, '\\');
            bodies.push(body);
        }
        tokens.push(token);
    }
    bodies
}

fn decode_custom_literal(source: &str, token: &TokenWithSpan, escape: char) -> Option<String> {
    let start = token.span.start;
    let end = token.span.end;
    let from = location_offset(source, start.line, start.column)?;
    let to = location_offset(source, end.line, end.column)?;
    let contents = source.get(from + 3..to)?.strip_suffix('\'')?;
    decode_unicode_string(contents, escape).filter(|decoded| !decoded.contains('\0'))
}

fn escape_character(token: &Token) -> Option<char> {
    let Token::SingleQuotedString(value) = token else {
        return None;
    };
    let mut chars = value.chars();
    let escape = chars.next()?;
    (chars.next().is_none()
        && !escape.is_ascii_hexdigit()
        && !escape.is_whitespace()
        && !matches!(escape, '+' | '\'' | '"'))
    .then_some(escape)
}

fn physical_line_offsets(
    token: &TokenWithSpan,
    value: &str,
    source_lines: &[&str],
    escape: char,
) -> Vec<usize> {
    let start = token.span.start.line.saturating_sub(1) as usize;
    let end = token.span.end.line.saturating_sub(1) as usize;
    let physical_breaks = end.saturating_sub(start);
    let decoded: Vec<_> = value
        .chars()
        .enumerate()
        .filter_map(|(index, ch)| (ch == '\n').then_some(index + 1))
        .collect();
    let prefix = match token.token {
        Token::EscapedStringLiteral(_) => "E'",
        Token::UnicodeStringLiteral(_) => "U&'",
        _ => return decoded,
    };
    if decoded.len() == physical_breaks {
        return decoded;
    }
    let Some(lines) = source_lines.get(start..end) else {
        return Vec::new();
    };
    let mut offset = 0;
    lines
        .iter()
        .enumerate()
        .map_while(|(index, raw)| {
            let fragment = if index == 0 {
                let column = token.span.start.column.saturating_sub(1) as usize;
                let (byte, _) = raw.char_indices().nth(column + prefix.len())?;
                &raw[byte..]
            } else {
                raw
            };
            if prefix == "U&'" {
                offset += decode_unicode_string(fragment, escape)?.chars().count();
                return Some(offset);
            }
            let literal = format!("{prefix}{fragment}'");
            let tokens = Tokenizer::new(&PostgreSqlDialect {}, &literal)
                .tokenize()
                .ok()?;
            offset += quoted(tokens.first()?)?.chars().count();
            Some(offset)
        })
        .collect()
}
