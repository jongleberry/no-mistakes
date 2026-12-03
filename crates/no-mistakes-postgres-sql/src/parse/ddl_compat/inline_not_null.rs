use super::word;
use sqlparser::ast::AlterTableOperation;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

pub(super) fn has_qualifier(tokens: &[TokenWithSpan]) -> bool {
    tokens.iter().any(|token| word(token, "NO")) && significant(tokens).windows(4).any(is_qualifier)
}

pub(crate) fn columns(tokens: &[TokenWithSpan]) -> Vec<Location> {
    if !tokens.iter().any(|token| word(token, "NO")) {
        return Vec::new();
    }
    markers(&significant(tokens))
        .into_iter()
        .flatten()
        .map(|(_, column)| column)
        .collect()
}

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let removals = markers(code)?;
    let mut rewritten = Vec::with_capacity(code.len() - 2 * removals.len());
    let mut copied = 0;
    for (start, _) in removals {
        rewritten.extend_from_slice(&code[copied..start]);
        copied = start + 2;
    }
    rewritten.extend_from_slice(&code[copied..]);
    Some(rewritten)
}

fn significant(tokens: &[TokenWithSpan]) -> Vec<TokenWithSpan> {
    tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.token,
                Token::Whitespace(_) | Token::SemiColon | Token::EOF
            )
        })
        .cloned()
        .collect()
}

fn is_qualifier(tokens: &[TokenWithSpan]) -> bool {
    tokens
        .iter()
        .zip(["NOT", "NULL", "NO", "INHERIT"])
        .all(|(token, keyword)| word(token, keyword))
}

fn markers(code: &[TokenWithSpan]) -> Option<Vec<(usize, Location)>> {
    let [alter, table, ..] = code else {
        return None;
    };
    if !word(alter, "ALTER") || !word(table, "TABLE") || !code.windows(4).any(is_qualifier) {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    parser.next_token();
    parser.next_token();
    let _ = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    let _ = parser.parse_keyword(Keyword::ONLY);
    parser.parse_object_name(false).ok()?;
    if parser.peek_token().token == Token::Mul {
        parser.next_token();
    }
    let first_operation = code
        .iter()
        .position(|token| token.span == parser.peek_token().span)?;
    let mut operation = first_operation;
    let mut qualifier = None;
    let mut depth = 0usize;
    let mut result = Vec::new();
    for at in first_operation..=code.len() {
        let token = code.get(at).map(|token| &token.token);
        if depth == 0 && matches!(token, Some(Token::Comma) | None) {
            if let Some(start) = qualifier.take() {
                let column = added_column(&code[operation..at], start - operation)?;
                result.push((start, column));
            }
            operation = at + 1;
        }
        if depth == 0
            && code.get(at..at + 4).is_some_and(is_qualifier)
            && qualifier.replace(at + 2).is_some()
        {
            return None;
        }
        match token {
            Some(Token::LParen | Token::LBracket) => depth += 1,
            Some(Token::RParen | Token::RBracket) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    (!result.is_empty()).then_some(result)
}

fn added_column(operation: &[TokenWithSpan], qualifier: usize) -> Option<Location> {
    let stripped = operation[..qualifier]
        .iter()
        .chain(&operation[qualifier + 2..])
        .cloned()
        .collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(stripped);
    let AlterTableOperation::AddColumn { column_def, .. } =
        parser.parse_alter_table_operation().ok()?
    else {
        return None;
    };
    (parser.peek_token().token == Token::EOF).then_some(column_def.name.span.start)
}
