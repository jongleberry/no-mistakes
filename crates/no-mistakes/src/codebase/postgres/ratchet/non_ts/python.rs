use super::{slice, Span};
use ruff_python_ast::token::TokenKind;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum PyComma {
    Drop,
    Keep,
    Tuple { commas: usize, in_lambda: bool },
}

pub(super) fn fingerprint_call(
    source: &str,
    start: u32,
    literals: Option<&BTreeMap<Span, String>>,
) -> String {
    let mut open_delims: Vec<(TokenKind, PyComma)> = Vec::new();
    let mut out: Vec<(TokenKind, Span)> = Vec::new();
    for (kind, span) in tokens(source).filter(|(token, _)| {
        !matches!(
            token,
            TokenKind::Comment | TokenKind::Newline | TokenKind::NonLogicalNewline
        )
    }) {
        if kind == TokenKind::String && matches!(out.last(), Some((TokenKind::String, _))) {
            out.last_mut().unwrap().1 .1 = span.1;
            continue;
        }
        match kind {
            TokenKind::Lpar => open_delims.push((
                TokenKind::Rpar,
                if is_call_callee(out.last()) {
                    PyComma::Drop
                } else {
                    PyComma::Tuple {
                        commas: 0,
                        in_lambda: false,
                    }
                },
            )),
            TokenKind::Lsqb => open_delims.push((
                TokenKind::Rsqb,
                if is_subscript_base(out.last()) {
                    PyComma::Keep
                } else {
                    PyComma::Drop
                },
            )),
            TokenKind::Lbrace => open_delims.push((TokenKind::Rbrace, PyComma::Drop)),
            TokenKind::Lambda => {
                if let Some((_, PyComma::Tuple { in_lambda, .. })) = open_delims.last_mut() {
                    *in_lambda = true;
                }
            }
            TokenKind::Colon => {
                if let Some((_, PyComma::Tuple { in_lambda, .. })) = open_delims.last_mut() {
                    *in_lambda = false;
                }
            }
            TokenKind::Comma => {
                if let Some((_, PyComma::Tuple { commas, in_lambda })) = open_delims.last_mut() {
                    if !*in_lambda {
                        *commas += 1;
                    }
                }
            }
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                if let Some((expected, policy)) = open_delims.pop() {
                    let drop = expected == kind
                        && match policy {
                            PyComma::Drop => true,
                            PyComma::Keep => false,
                            PyComma::Tuple { commas, .. } => commas > 1,
                        };
                    if drop && matches!(out.last(), Some((TokenKind::Comma, _))) {
                        out.pop();
                    }
                }
            }
            _ => {}
        }
        out.push((kind, span));
    }
    crate::check_ratchet::fingerprint(out.into_iter().map(|(_, (left, right))| {
        literals
            .and_then(|literals| literals.get(&(start + left, start + right)))
            .map_or_else(|| slice(source, (left, right)), String::as_str)
    }))
}

fn is_call_callee(prev: Option<&(TokenKind, Span)>) -> bool {
    prev.is_some_and(|(kind, _)| {
        matches!(
            kind,
            TokenKind::Identifier | TokenKind::Rpar | TokenKind::Rsqb
        ) || kind.is_soft_keyword()
    })
}

fn is_subscript_base(prev: Option<&(TokenKind, Span)>) -> bool {
    prev.is_some_and(|(kind, _)| {
        matches!(
            kind,
            TokenKind::Identifier
                | TokenKind::Rpar
                | TokenKind::Rsqb
                | TokenKind::Rbrace
                | TokenKind::String
                | TokenKind::Int
                | TokenKind::Float
                | TokenKind::Complex
                | TokenKind::True
                | TokenKind::False
                | TokenKind::None
                | TokenKind::Ellipsis
        ) || kind.is_soft_keyword()
    })
}

pub(super) fn tokens(source: &str) -> impl Iterator<Item = (TokenKind, Span)> + '_ {
    let mut lexer = ruff_python_parser::lexer::lex(source, ruff_python_parser::Mode::Module);
    std::iter::from_fn(move || {
        let token = lexer.next_token();
        let range = lexer.current_range();
        (token != TokenKind::EndOfFile)
            .then_some((token, (range.start().to_u32(), range.end().to_u32())))
    })
}
