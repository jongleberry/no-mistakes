use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

// Rewrites delete tokens or insert/replace generated-column STORED.
pub(super) fn align(tokens: &[Token], original: &[TokenWithSpan]) -> Vec<TokenWithSpan> {
    let mut at = 0;
    tokens
        .iter()
        .map(|token| {
            let stored = matches!(token, Token::Word(word) if word.keyword == Keyword::STORED);
            let virtual_ = original.get(at).is_some_and(|token| {
            matches!(&token.token, Token::Word(word) if word.keyword == Keyword::VIRTUAL)
        });
            let inserted =
                stored && !virtual_ && original.get(at).is_none_or(|source| source.token != *token);
            if !(inserted || stored && virtual_) {
                while at < original.len() && original[at].token != *token {
                    at += 1;
                }
            }
            // parse_chunks supplies only nonempty source chunks.
            let source = original.get(at).unwrap_or(&original[original.len() - 1]);
            let value = TokenWithSpan::new(token.clone(), source.span);
            if !inserted {
                at += 1;
            }
            value
        })
        .collect()
}

/// Place a peeled `DO` body on the opening dollar quote's line and column.
pub(super) fn align_do_body(body: &str, original: Option<&[TokenWithSpan]>) -> String {
    let Some((line, column, tag)) = original.and_then(dollar_quote) else {
        return body.to_string();
    };
    let opener = 2 + tag.chars().count();
    format!(
        "{}{}{body}",
        "\n".repeat(line.saturating_sub(1)),
        " ".repeat(column.saturating_add(opener).saturating_sub(1))
    )
}

/// Flatten decoded `chr()` text onto the chunk's first source line.
pub(super) fn align_chr_sql(sql: &str, original: Option<&[TokenWithSpan]>) -> String {
    let flat = sql.replace(['\n', '\r'], " ");
    format!(
        "{}{flat}",
        "\n".repeat(chunk_line(original).saturating_sub(1))
    )
}

fn dollar_quote(tokens: &[TokenWithSpan]) -> Option<(usize, usize, &str)> {
    tokens.iter().find_map(|token| match &token.token {
        Token::DollarQuotedString(quoted) => Some((
            token.span.start.line as usize,
            token.span.start.column as usize,
            quoted.tag.as_deref().unwrap_or(""),
        )),
        _ => None,
    })
}

fn chunk_line(original: Option<&[TokenWithSpan]>) -> usize {
    chunk_start(original).map_or(1, |start| start.line as usize)
}

pub(in super::super) fn chunk_start(original: Option<&[TokenWithSpan]>) -> Option<Location> {
    original?
        .iter()
        .find(|token| !matches!(token.token, Token::Whitespace(_)))
        .map(|token| token.span.start)
}

pub(super) fn parser_error_line(
    parsed: &Result<sqlparser::ast::Statement, sqlparser::parser::ParserError>,
    parser: &sqlparser::parser::Parser<'_>,
    tokens: Option<&[TokenWithSpan]>,
) -> Option<usize> {
    let token = parser.peek_token_ref();
    if let Err(sqlparser::parser::ParserError::ParserError(message)) = parsed {
        if let Some((_, location)) = message.rsplit_once(" at Line: ") {
            return location.split_once(", Column: ")?.0.parse().ok();
        }
        return tokens?
            .iter()
            .rev()
            .find(|token| !matches!(token.token, Token::Whitespace(_)))?
            .span
            .start
            .line
            .try_into()
            .ok()
            .filter(|line| *line > 0);
    }
    (!matches!(token.token, Token::EOF) && token.span.start.line > 0)
        .then_some(token.span.start.line as usize)
}
