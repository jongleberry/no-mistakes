//! PostgreSQL joins plain string constants only across whitespace with a newline.
pub(crate) mod escape;

use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

pub(crate) fn prepare(tokens: &mut Vec<TokenWithSpan>) {
    fold(tokens, false);
}

pub(crate) fn prepare_procedural(tokens: &mut Vec<TokenWithSpan>) {
    fold(tokens, true);
}

fn fold(tokens: &mut Vec<TokenWithSpan>, raw_escapes: bool) {
    let mut output: Vec<TokenWithSpan> = Vec::with_capacity(tokens.len());
    let mut input = std::mem::take(tokens).into_iter().peekable();
    while let Some(mut token) = input.next() {
        let escaped = matches!(token.token, Token::EscapedStringLiteral(_));
        if let Token::SingleQuotedString(value) | Token::EscapedStringLiteral(value) =
            &mut token.token
        {
            let mut bytes = Vec::new();
            let decode_bytes = escaped && raw_escapes;
            if decode_bytes && escape::append(value, &mut bytes, |_, _| {}).is_none() {
                return;
            }
            loop {
                let mut gap = Vec::new();
                // PostgreSQL's quote-continuation scanner accepts line comments,
                // but a block comment terminates the literal even with a newline.
                while input.peek().is_some_and(|next| {
                    matches!(
                        next.token,
                        Token::Whitespace(
                            Whitespace::Space
                                | Whitespace::Tab
                                | Whitespace::Newline
                                | Whitespace::SingleLineComment { .. }
                        )
                    )
                }) {
                    gap.push(input.next().unwrap());
                }
                let newline = gap
                    .iter()
                    .any(|part| part.span.end.line > part.span.start.line);
                let continuation =
                    input
                        .peek()
                        .filter(|_| newline)
                        .and_then(|next| match &next.token {
                            Token::SingleQuotedString(part) => Some(part),
                            _ => None,
                        });
                let continuation = match continuation {
                    Some(part) if decode_bytes => {
                        if escape::append(part, &mut bytes, |_, _| {}).is_none() {
                            return;
                        }
                        Some(String::new())
                    }
                    Some(part) if escaped => escape::decode(part),
                    part => part.cloned(),
                };
                if let Some(part) = continuation {
                    let next = input.next().unwrap();
                    value.push_str(&part);
                    // Remove consumed gap tokens so token ends stay monotonic.
                    token.span.end = next.span.end;
                } else {
                    if decode_bytes {
                        let Ok(decoded) = String::from_utf8(bytes) else {
                            return;
                        };
                        *value = decoded;
                    }
                    output.push(token);
                    output.extend(gap);
                    break;
                }
            }
        } else {
            output.push(token);
        }
    }
    *tokens = output;
}
