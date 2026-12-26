use super::word;
use sqlparser::ast::{MergeInsertExpr, MergeInsertKind};
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// The parser-only VALUES and opening parenthesis share the original DEFAULT
/// span. Real VALUES (DEFAULT) has distinct tokens and writes a positional slot.
pub(crate) fn is_default_values(insert: &MergeInsertExpr) -> bool {
    let span = insert.kind_token.0.span;
    matches!(&insert.kind, MergeInsertKind::Values(values)
        if span.start.line != 0 && matches!(values.rows.as_slice(), [row] if row.opening_token.0.span == span))
}

/// Standalone source facts do not use the utility-statement rewrites. Share
/// just this action rewrite and retain trivia and locations outside the action.
pub(crate) fn prepare_merge_defaults(tokens: &mut Vec<TokenWithSpan>) {
    if let Some(rewritten) = rewrite(tokens) {
        *tokens = rewritten;
    }
}

pub(super) fn rewrite(tokens: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !tokens.iter().any(|token| word(token, "MERGE")) {
        return None;
    }
    let code: Vec<_> = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let mut output = Vec::new();
    let mut start = 0;
    for (index, clause) in code.windows(4).enumerate() {
        if !["THEN", "INSERT", "DEFAULT", "VALUES"]
            .iter()
            .zip(clause)
            .all(|(expected, (_, token))| word(token, expected))
            || code.get(index + 4).is_some_and(|(_, next)| {
                !matches!(next.token, Token::RParen | Token::SemiColon | Token::EOF)
                    && !word(next, "WHEN")
                    && !word(next, "RETURNING")
            })
        {
            continue;
        }
        let (at, default) = clause[2];
        output.extend_from_slice(&tokens[start..at]);
        output.push(TokenWithSpan::new(
            Token::make_keyword("VALUES"),
            default.span,
        ));
        output.push(TokenWithSpan::new(Token::LParen, default.span));
        output.push(default.clone());
        output.push(TokenWithSpan::new(Token::RParen, clause[3].1.span));
        start = clause[3].0 + 1;
    }
    if start == 0 {
        return None;
    }
    output.extend_from_slice(&tokens[start..]);
    Some(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
