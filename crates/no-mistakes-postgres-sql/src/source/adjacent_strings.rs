//! PostgreSQL joins plain string constants only across whitespace with a newline.
pub(crate) mod escape;

use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

#[derive(Default)]
pub(crate) struct ContinuationGap {
    newline: bool,
    blocked: bool,
}

impl ContinuationGap {
    pub(crate) fn push(&mut self, whitespace: &Whitespace) {
        match whitespace {
            Whitespace::Newline | Whitespace::SingleLineComment { .. } => self.newline = true,
            Whitespace::MultiLineComment(_) => self.blocked = true,
            Whitespace::Space | Whitespace::Tab => {}
        }
    }

    pub(crate) fn joins(&self) -> bool {
        self.newline && !self.blocked
    }
}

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
                let mut boundary = ContinuationGap::default();
                while let Some(Token::Whitespace(ws)) = input.peek().map(|next| &next.token) {
                    boundary.push(ws);
                    gap.push(input.next().unwrap());
                }
                let continuation =
                    input
                        .peek()
                        .filter(|_| boundary.joins())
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
