use super::{comment::string_constant, word};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let at = routine_start(code)?;
    let open = argument_open(code, at);
    let start = open.map_or(code.len(), |open| open + 1);
    let mut rewritten = code[..start].to_vec();
    let suffix = &code[start..];
    if let Some((close, arguments)) = suffix.split_last() {
        if close.token == Token::RParen && argument_list(arguments).is_some() {
            rewritten.push(close.clone());
            return Some(rewritten);
        }
    }
    // Keep malformed arguments out of sqlparser's routine declaration parser.
    let span = suffix.first().or_else(|| rewritten.last())?.span;
    rewritten.push(TokenWithSpan::new(Token::RBracket, span));
    Some(rewritten)
}

pub(crate) fn arguments(tokens: &[TokenWithSpan]) -> Option<Vec<String>> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.token,
                Token::Whitespace(_) | Token::SemiColon | Token::EOF
            )
        })
        .cloned()
        .collect();
    let open = argument_open(&code, routine_start(&code)?)?;
    let (close, arguments) = code[open + 1..].split_last()?;
    (close.token == Token::RParen)
        .then(|| argument_list(arguments))
        .flatten()
}

fn routine_start(code: &[TokenWithSpan]) -> Option<usize> {
    let head = code.iter().take(5).cloned().collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(head);
    if !parser.parse_keyword(Keyword::CREATE) {
        return None;
    }
    let _ = parser.parse_keywords(&[Keyword::OR, Keyword::REPLACE]);
    let _ = parser.parse_keyword(Keyword::CONSTRAINT);
    if !parser.parse_keyword(Keyword::TRIGGER) {
        return None;
    }
    code.windows(2)
        .position(|pair| {
            word(&pair[0], "EXECUTE") && (word(&pair[1], "FUNCTION") || word(&pair[1], "PROCEDURE"))
        })
        .map(|position| position + 2)
}

fn argument_open(code: &[TokenWithSpan], at: usize) -> Option<usize> {
    code[at..]
        .iter()
        .position(|token| token.token == Token::LParen)
        .map(|position| position + at)
}

fn argument_list(tokens: &[TokenWithSpan]) -> Option<Vec<String>> {
    if tokens.is_empty() {
        return Some(Vec::new());
    }
    tokens
        .split(|token| token.token == Token::Comma)
        .map(argument)
        .collect()
}

fn argument(tokens: &[TokenWithSpan]) -> Option<String> {
    if let [token] = tokens {
        match &token.token {
            Token::Word(word) if !word.value.is_empty() => {
                return Some(crate::idents::ident_key(
                    &word.clone().into_ident(token.span),
                ));
            }
            Token::Number(number, _) => {
                let integer = crate::numeric_literal::integer(number)
                    .ok()
                    .and_then(|value| i32::try_from(value).ok());
                return Some(integer.map_or_else(|| number.clone(), |value| value.to_string()));
            }
            _ => {}
        }
    }
    string_constant(tokens)
}
