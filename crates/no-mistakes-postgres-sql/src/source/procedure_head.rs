//! A `CREATE PROCEDURE … BEGIN ATOMIC` is read by the function grammar, the only
//! one that takes `OR REPLACE`, `SECURITY` and `SET`.
use sqlparser::ast::CreateFunction;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

/// The index into `code`, the positions of the significant tokens, of
/// `PROCEDURE` when `code` starts a `CREATE [OR REPLACE] PROCEDURE`.
pub(crate) fn procedure_keyword(tokens: &[TokenWithSpan], code: &[usize]) -> Option<usize> {
    let word = |at: usize, value: &str| {
        matches!(code.get(at).map(|at| &tokens[*at].token), Some(Token::Word(word))
            if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(value))
    };
    let kind = if word(1, "OR") && word(2, "REPLACE") {
        3
    } else {
        1
    };
    (word(0, "CREATE") && word(kind, "PROCEDURE")).then_some(kind)
}

/// Whether the header carries no clause only a function may carry.
pub(crate) fn procedural(function: &CreateFunction) -> bool {
    function.return_type.is_none()
        && function.behavior.is_none()
        && function.called_on_null.is_none()
        && function.parallel.is_none()
}

/// Present each procedure with a `BEGIN ATOMIC` body as a function, and return
/// where those statements start.
pub(super) fn prepare(tokens: &mut [TokenWithSpan]) -> Vec<Location> {
    let code: Vec<_> = (0..tokens.len())
        .filter(|at| !matches!(tokens[*at].token, Token::Whitespace(_)))
        .collect();
    let ends: Vec<_> = (0..code.len())
        .filter(|at| tokens[code[*at]].token == Token::SemiColon)
        .collect();
    let mut procedures = Vec::new();
    let mut start = 0;
    for end in ends.into_iter().chain([code.len()]) {
        let mut statement = &code[start.min(end)..end];
        start = end + 1;
        // The `\.` that ends COPY stdin data is not part of the statement after it.
        while let [first, second, rest @ ..] = statement {
            if tokens[*first].token != Token::Backslash || tokens[*second].token != Token::Period {
                break;
            }
            statement = rest;
        }
        let Some(kind) = procedure_keyword(tokens, statement) else {
            continue;
        };
        let atomic = statement.windows(2).any(|pair| {
            matches!(&tokens[pair[0]].token, Token::Word(word) if word.keyword == Keyword::BEGIN)
                && super::begin_atomic::is_keyword(&tokens[pair[1]].token)
        });
        if atomic {
            // Preserve the spelling so the dialect can reject function-only options.
            if let Token::Word(word) = &mut tokens[statement[kind]].token {
                word.keyword = Keyword::FUNCTION;
            }
            procedures.push(tokens[statement[0]].span.start);
        }
    }
    procedures
}
