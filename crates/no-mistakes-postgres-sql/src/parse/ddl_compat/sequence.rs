//! PostgreSQL sequence ownership and identity sequence-name compatibility for `pg_dump`.
use super::{expect_end, word};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    rewrite_alter_sequence(code).or_else(|| rewrite_identity_sequence_name(code))
}

fn rewrite_alter_sequence(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    if !parser.parse_keywords(&[Keyword::ALTER, Keyword::SEQUENCE]) {
        return None;
    }
    let _ = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    let name = parser.parse_object_name(false).ok()?;
    if parser.parse_keywords(&[Keyword::OWNED, Keyword::BY]) {
        let owner = if parser.parse_keyword(Keyword::NONE) {
            "NONE".to_string()
        } else {
            parser.parse_object_name(false).ok()?.to_string()
        };
        expect_end(&mut parser).ok()?;
        let sql = format!("CREATE SEQUENCE IF NOT EXISTS {name} OWNED BY {owner}");
        let mut rewritten = crate::parse::unicode::tokenize_with_location(&sql, false);
        for token in &mut rewritten {
            token.span = code[0].span;
        }
        return Some(rewritten);
    }
    if parser.parse_keywords(&[Keyword::OWNER, Keyword::TO]) {
        let valid_owner = parser.parse_keyword(Keyword::CURRENT_USER)
            || parser.parse_keyword(Keyword::CURRENT_ROLE)
            || parser.parse_keyword(Keyword::SESSION_USER)
            || parser.parse_identifier().is_ok();
        if !valid_owner {
            return None;
        }
        expect_end(&mut parser).ok()?;
        return Some(
            ["DISCARD", "PLANS"]
                .map(|kw| TokenWithSpan::new(Token::make_keyword(kw), code[0].span))
                .to_vec(),
        );
    }
    None
}

fn rewrite_identity_sequence_name(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !code.first().is_some_and(|token| word(token, "ALTER")) {
        return None;
    }
    let seq_pos = code
        .windows(2)
        .position(|pair| word(&pair[0], "SEQUENCE") && word(&pair[1], "NAME"))?;
    let mut parser =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code[seq_pos + 2..].to_vec());
    let _ = parser.parse_object_name(false).ok()?;
    let next_span = parser.peek_token().span;
    let resume = code
        .iter()
        .enumerate()
        .skip(seq_pos + 2)
        .find_map(|(idx, token)| (token.span == next_span).then_some(idx))?;
    let (prefix_end, suffix_start) = if seq_pos > 0
        && code[seq_pos - 1].token == Token::LParen
        && code.get(resume).is_some_and(|t| t.token == Token::RParen)
    {
        (seq_pos - 1, resume + 1)
    } else {
        (seq_pos, resume)
    };
    let rewritten: Vec<_> = code[..prefix_end]
        .iter()
        .chain(&code[suffix_start..])
        .cloned()
        .collect();
    let mut check =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(rewritten.clone());
    let Statement::AlterTable(_) = check.parse_statement().ok()? else {
        return None;
    };
    (check.peek_token().token == Token::EOF).then_some(rewritten)
}
