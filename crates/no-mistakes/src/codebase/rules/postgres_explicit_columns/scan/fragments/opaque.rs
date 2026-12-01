use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Whether an unrecoverable `append` (an `Opaque` marker the extractor left in
/// the piece list) may change what the joined text means. A marker before the
/// last recovered piece may add columns, tables or aliases. A marker after it
/// only adds a trailing clause, unless the text is still inside parentheses or
/// ends at `ORDER BY`, `GROUP BY` or a comma. See the rule doc, "Split statements".
pub(super) fn blocks_narrowing(fragments: &[CallSqlFragment], text: &str) -> bool {
    let is_marker = |f: &CallSqlFragment| f.assembly == CallSqlFragmentAssembly::Opaque;
    let Some(first) = fragments.iter().position(is_marker) else {
        return false;
    };
    fragments[first..].iter().any(|f| !is_marker(f)) || open_tail(text)
}

/// The clause is still open when the text ends inside parentheses, after a
/// comma, or at `ORDER BY` / `GROUP BY`. Text the tokenizer rejects (an
/// unterminated string or comment) is treated as open, so it blocks narrowing.
fn open_tail(text: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, text).tokenize() else {
        return true;
    };
    let significant: Vec<&Token> = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let depth = significant.iter().fold(0i64, |depth, token| match token {
        Token::LParen => depth + 1,
        Token::RParen => depth - 1,
        _ => depth,
    });
    let keyword = |token: Option<&&Token>| match token {
        Some(Token::Word(word)) => word.keyword,
        _ => Keyword::NoKeyword,
    };
    let mut tail = significant.iter().rev();
    let last = keyword(tail.next());
    let before = keyword(tail.next());
    let by_clause = last == Keyword::BY && matches!(before, Keyword::ORDER | Keyword::GROUP);
    depth > 0 || by_clause || matches!(significant.last(), Some(Token::Comma))
}
