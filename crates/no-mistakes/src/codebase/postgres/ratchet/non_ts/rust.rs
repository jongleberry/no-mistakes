use super::{rust_tokens, slice};
use ra_ap_rustc_lexer::TokenKind;

pub(super) fn fingerprint_call(source: &str) -> String {
    crate::check_ratchet::fingerprint(rust_call_tokens(source))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RustDelim {
    Paren,
    Bracket,
    Brace,
}

#[derive(Clone, Copy)]
enum RustComma {
    Drop,
    Keep,
    Tuple(usize),
}

fn rust_call_tokens(source: &str) -> Vec<&str> {
    let mut open = Vec::new();
    let mut out = Vec::new();
    for (token, span) in rust_tokens(source) {
        if matches!(
            token,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            continue;
        }
        let lexeme = slice(source, span);
        let prev = out.last().copied();
        match lexeme {
            "(" => open.push((
                RustDelim::Paren,
                if prev == Some("!") {
                    RustComma::Keep
                } else if is_rust_callee(prev) {
                    RustComma::Drop
                } else {
                    RustComma::Tuple(0)
                },
            )),
            "[" | "{" => {
                let delim = if lexeme == "[" {
                    RustDelim::Bracket
                } else {
                    RustDelim::Brace
                };
                let policy = if prev == Some("!") {
                    RustComma::Keep
                } else {
                    RustComma::Drop
                };
                open.push((delim, policy));
            }
            "," => {
                if let Some((_, RustComma::Tuple(count))) = open.last_mut() {
                    *count += 1;
                }
            }
            ")" | "]" | "}" => {
                let close = match lexeme {
                    ")" => RustDelim::Paren,
                    "]" => RustDelim::Bracket,
                    _ => RustDelim::Brace,
                };
                if let Some((expected, policy)) = open.pop() {
                    let drop = expected == close
                        && match policy {
                            RustComma::Drop => true,
                            RustComma::Keep => false,
                            RustComma::Tuple(count) => count > 1,
                        };
                    if drop && prev == Some(",") {
                        out.pop();
                    }
                }
            }
            _ => {}
        }
        out.push(lexeme);
    }
    out
}

fn is_rust_callee(prev: Option<&str>) -> bool {
    const KEYWORDS: &[&str] = &[
        "return", "in", "if", "match", "else", "while", "for", "let", "loop", "break", "yield",
        "as", "where", "mut", "ref", "type", "dyn",
    ];
    prev.is_some_and(|token| {
        let first = token.as_bytes()[0];
        ((first.is_ascii_alphabetic() || first == b'_') && !KEYWORDS.contains(&token))
            || matches!(token, ")" | "]" | ">")
    })
}
