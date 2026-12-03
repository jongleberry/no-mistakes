//! Repair sqlparser's decimal and range ambiguity in procedural headers.
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::borrow::Cow;

pub(super) fn marker(token: &Token) -> bool {
    matches!(token, Token::CustomBinaryOperator(value) if value == "..")
}

pub(super) fn normalize(tokens: &[TokenWithSpan]) -> Vec<TokenWithSpan> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut at = 0;
    while at < tokens.len() {
        let token = &tokens[at].token;
        // Keep whitespace/comments in this pass: `1. .bound` is not `1..bound`.
        let left = match token {
            Token::Number(value, false) => value.strip_suffix('.').map(Some),
            Token::Period => Some(None),
            _ => None,
        };
        let right = tokens.get(at + 1).and_then(|next| match &next.token {
            Token::Number(value, false) => value.strip_prefix('.').map(Some),
            Token::Period => Some(None),
            _ => None,
        });
        if let (Some(left), Some(right)) = (left, right) {
            let suffix = at + 1;
            if let Some(left) = left {
                out.push(replace(&tokens[at], Token::Number(left.into(), false)));
            }
            out.push(replace(
                &tokens[at],
                Token::CustomBinaryOperator("..".into()),
            ));
            at += 2;
            if let Some(right) = right {
                // After `1.5..2.5`, sqlparser emits `.2` and `.5` separately.
                // Rejoin one adjacent fractional suffix; extra dots remain invalid.
                let fraction = tokens.get(at).and_then(|next| match &next.token {
                    Token::Number(value, false)
                        if right.bytes().all(|byte| byte.is_ascii_digit())
                            && value.starts_with('.') =>
                    {
                        Some(value)
                    }
                    _ => None,
                });
                let value = if let Some(fraction) = fraction {
                    at += 1;
                    format!("{right}{fraction}")
                } else {
                    right.into()
                };
                out.push(replace(&tokens[suffix], Token::Number(value, false)));
            }
        } else {
            out.push(tokens[at].clone());
            at += 1;
        }
    }
    out
}

fn replace(source: &TokenWithSpan, token: Token) -> TokenWithSpan {
    TokenWithSpan {
        token,
        span: source.span,
    }
}

pub(super) fn code_tokens(tokens: &[TokenWithSpan]) -> Vec<Cow<'_, Token>> {
    use crate::source::adjacent_strings::escape;
    let mut code: Vec<Cow<'_, Token>> = Vec::new();
    let mut saw_newline = false;
    let mut saw_block_comment = false;
    let mut pending_escape: Option<Vec<u8>> = None;
    for item in tokens {
        if let Token::Whitespace(ws) = &item.token {
            match ws {
                Whitespace::Newline | Whitespace::SingleLineComment { .. } => saw_newline = true,
                Whitespace::MultiLineComment(_) => saw_block_comment = true,
                Whitespace::Space | Whitespace::Tab => {}
            }
            continue;
        }
        let continuation = saw_newline && !saw_block_comment;
        saw_newline = false;
        saw_block_comment = false;
        if item.token == Token::SemiColon {
            flush_escape(&mut code, &mut pending_escape);
            continue;
        }
        let after_uescape = code.len() >= 2
            && matches!(
                code[code.len() - 2].as_ref(),
                Token::Word(word) if word.quote_style.is_none() && word.keyword == Keyword::UESCAPE
            );
        if let (true, false, Token::SingleQuotedString(next)) =
            (continuation, after_uescape, &item.token)
        {
            match code.last_mut().map(Cow::to_mut) {
                Some(Token::SingleQuotedString(text)) => {
                    text.push_str(next);
                    continue;
                }
                Some(Token::EscapedStringLiteral(first)) => {
                    let mut bytes = match pending_escape.take() {
                        Some(bytes) => bytes,
                        None => {
                            let mut bytes = Vec::new();
                            if escape::append(first, &mut bytes, |_, _| {}).is_none() {
                                code.push(Cow::Borrowed(&item.token));
                                continue;
                            }
                            bytes
                        }
                    };
                    if escape::append(next, &mut bytes, |_, _| {}).is_some() {
                        pending_escape = Some(bytes);
                        continue;
                    }
                }
                _ => {}
            }
        }
        flush_escape(&mut code, &mut pending_escape);
        code.push(Cow::Borrowed(&item.token));
    }
    flush_escape(&mut code, &mut pending_escape);
    code
}

fn flush_escape(code: &mut [Cow<'_, Token>], pending: &mut Option<Vec<u8>>) {
    let Some(bytes) = pending.take() else {
        return;
    };
    if let (Some(last), Ok(decoded)) = (code.last_mut(), String::from_utf8(bytes)) {
        *last = Cow::Owned(Token::EscapedStringLiteral(decoded));
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
