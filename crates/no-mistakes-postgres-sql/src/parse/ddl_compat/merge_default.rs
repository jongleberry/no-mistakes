use super::word;
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// With no column list, VALUES (DEFAULT) also defaults every omitted column.
/// Keep INSERT as an insert action so write and generated-column checks see it.
pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !word(code.first()?, "MERGE") {
        return None;
    }
    let mut output = Vec::new();
    let mut start = 0;
    for (index, clause) in code.windows(4).enumerate() {
        if !["THEN", "INSERT", "DEFAULT", "VALUES"]
            .iter()
            .zip(clause)
            .all(|(expected, token)| word(token, expected))
            || code
                .get(index + 4)
                .is_some_and(|next| !word(next, "WHEN") && !word(next, "RETURNING"))
        {
            continue;
        }
        output.extend_from_slice(&code[start..index + 2]);
        let span = clause[2].span;
        output.push(TokenWithSpan::new(Token::make_keyword("VALUES"), span));
        output.push(TokenWithSpan::new(Token::LParen, span));
        output.push(clause[2].clone());
        output.push(TokenWithSpan::new(Token::RParen, clause[3].span));
        start = index + 4;
    }
    if start == 0 {
        return None;
    }
    output.extend_from_slice(&code[start..]);
    Some(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
