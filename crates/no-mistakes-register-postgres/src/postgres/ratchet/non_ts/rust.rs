use super::{rust_tokens, slice};
use ra_ap_rustc_lexer::TokenKind;

pub(super) fn fingerprint_call(source: &str) -> String {
    no_mistakes_core::check_ratchet::fingerprint(rust_call_tokens(source))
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
    Tuple { open_start: u32, commas: usize },
}

fn rust_call_tokens(source: &str) -> Vec<&str> {
    let mut open: Vec<(RustDelim, RustComma)> = Vec::new();
    let mut out = Vec::new();
    let mut prev_kind = None;
    for (token, span) in rust_tokens(source) {
        if matches!(
            token,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            continue;
        }
        let lexeme = slice(source, span);
        let prev = out.last().copied();
        let in_macro = prev == Some("!") || matches!(open.last(), Some((_, RustComma::Keep)));
        match lexeme {
            "(" => open.push((
                RustDelim::Paren,
                if in_macro {
                    RustComma::Keep
                } else if is_rust_callee(prev_kind.zip(prev)) {
                    RustComma::Drop
                } else {
                    RustComma::Tuple {
                        open_start: span.0,
                        commas: 0,
                    }
                },
            )),
            "[" | "{" => {
                let delim = if lexeme == "[" {
                    RustDelim::Bracket
                } else {
                    RustDelim::Brace
                };
                open.push((
                    delim,
                    if in_macro {
                        RustComma::Keep
                    } else {
                        RustComma::Drop
                    },
                ));
            }
            "," => {
                if let Some((_, RustComma::Tuple { commas, .. })) = open.last_mut() {
                    *commas += 1;
                }
            }
            ")" | "]" | "}" => {
                let close = match lexeme {
                    ")" => RustDelim::Paren,
                    "]" => RustDelim::Bracket,
                    _ => RustDelim::Brace,
                };
                if let Some((expected, policy)) = open.pop() {
                    if expected == close && prev == Some(",") {
                        let drop = match policy {
                            RustComma::Drop => true,
                            RustComma::Keep => false,
                            RustComma::Tuple { open_start, commas } => drop_tuple_trailing_comma(
                                &source[open_start as usize..span.1 as usize],
                                commas,
                            ),
                        };
                        if drop {
                            out.pop();
                        }
                    }
                }
            }
            _ => {}
        }
        out.push(lexeme);
        prev_kind = Some(token);
    }
    out
}

fn drop_tuple_trailing_comma(slice: &str, commas: usize) -> bool {
    if let Ok(expr) = syn::parse_str::<syn::Expr>(slice) {
        return matches!(expr, syn::Expr::Tuple(tuple) if tuple.elems.len() > 1);
    }
    if let Ok(syn::Pat::Tuple(tuple)) = syn::parse::Parser::parse_str(syn::Pat::parse_single, slice)
    {
        return tuple.elems.len() > 1;
    }
    if let Ok(syn::Type::Tuple(tuple)) = syn::parse_str::<syn::Type>(slice) {
        return tuple.elems.len() > 1;
    }
    commas > 1
}

fn is_rust_callee(prev: Option<(ra_ap_rustc_lexer::TokenKind, &str)>) -> bool {
    use ra_ap_rustc_lexer::TokenKind;
    const KEYWORDS: &[&str] = &[
        "return", "in", "if", "match", "else", "while", "for", "let", "loop", "break", "yield",
        "as", "where", "mut", "ref", "type", "dyn",
    ];
    prev.is_some_and(|(kind, token)| {
        matches!(kind, TokenKind::RawIdent)
            || (matches!(kind, TokenKind::Ident) && !KEYWORDS.contains(&token))
            || matches!(token, ")" | "]" | ">")
    })
}
