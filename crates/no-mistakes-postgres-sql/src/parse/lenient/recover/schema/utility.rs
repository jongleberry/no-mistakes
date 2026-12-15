use super::guarded_prefix;
use crate::parse::procedural_boundary;
use sqlparser::tokenizer::Token;

pub(super) fn utility_start(tokens: &[Token], index: usize, procedural_body: bool) -> bool {
    let code: Vec<_> = tokens[index..]
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let word = |at: usize, value: &str| matches!(code.get(at), Some(Token::Word(word)) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(value));
    if (word(0, "CREATE") || word(0, "ALTER") || word(0, "DROP"))
        && word(1, "FOREIGN")
        && word(2, "TABLE")
    {
        return guarded_prefix(&tokens[..index], true);
    }
    let modifier = if word(1, "LOCAL") || word(1, "GLOBAL") {
        2
    } else {
        1
    };
    if procedural_body
        && word(0, "CREATE")
        && (word(modifier, "TEMP") || word(modifier, "TEMPORARY"))
        && word(modifier + 1, "TABLE")
        && branch_action(&tokens[..index])
    {
        // The parser accepts a bare table name. Require a definition or
        // query before letting recovery validate the entire statement.
        let plain: Vec<_> = code[..1]
            .iter()
            .chain(&code[modifier..])
            .copied()
            .cloned()
            .collect();
        if crate::parse::lenient::pg_ident::table_head(&plain)
            .is_some_and(|at| plain.get(at) == Some(&Token::LParen))
        {
            return guarded_prefix(&tokens[..index], true);
        }
    }
    let recognized = procedural_body && word(0, "DROP") && (word(1, "FUNCTION") || word(1, "TYPE"))
        || word(0, "COMMENT") && word(1, "ON")
        || word(0, "ALTER") && (word(1, "INDEX") || word(1, "TEXT") && word(2, "SEARCH"))
        || word(0, "CREATE") && creates_utility(&code, word, procedural_body);
    recognized && guarded_prefix(&tokens[..index], false)
}

fn creates_utility(
    code: &[&Token],
    word: impl Fn(usize, &str) -> bool,
    procedural_body: bool,
) -> bool {
    let creates_routine =
        word(1, "FUNCTION") || word(1, "OR") && word(2, "REPLACE") && word(3, "FUNCTION");
    word(1, "INDEX")
        || word(1, "UNIQUE") && word(2, "INDEX")
        || (word(1, "TEMP") || word(1, "TEMPORARY"))
            && word(2, "TABLE")
            && procedural_boundary::find(code.iter().copied().enumerate(), "AS").is_some()
        || word(1, "TYPE")
        || procedural_body && (word(1, "DOMAIN") || word(1, "SEQUENCE") || creates_routine)
        || word(1, "SCHEMA")
        || word(1, "TRIGGER")
        || word(1, "TEXT") && word(2, "SEARCH")
        || word(1, "OR") && word(2, "REPLACE") && word(3, "TRIGGER")
}

// Leave ordinary BEGIN bodies on their existing recovery path, which
// preserves quoted TABLE arms in subsequent queries.
fn branch_action(prefix: &[Token]) -> bool {
    matches!(
        prefix.iter().rev().find(|t| !matches!(t, Token::Whitespace(_))),
        Some(Token::Word(word)) if word.quote_style.is_none()
            && (word.value.eq_ignore_ascii_case("THEN") || word.value.eq_ignore_ascii_case("ELSE"))
    )
}
