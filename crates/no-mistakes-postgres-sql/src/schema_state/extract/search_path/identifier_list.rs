use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

pub(super) fn parse_search_path_list(value: &str) -> Option<Vec<String>> {
    if value.trim().is_empty() {
        return Some(Vec::new());
    }
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, value)
        .tokenize()
        .ok()?;
    tokens
        .split(|token| *token == Token::Comma)
        .map(parse_element)
        .collect()
}

fn parse_element(tokens: &[Token]) -> Option<String> {
    let whitespace = |token: &&Token| {
        matches!(
            token,
            Token::Whitespace(Whitespace::Space | Whitespace::Tab | Whitespace::Newline)
        )
    };
    let start = tokens.iter().position(|token| !whitespace(&token))?;
    let end = tokens.iter().rposition(|token| !whitespace(&token))? + 1;
    let tokens = &tokens[start..end];
    if let [Token::Word(word)] = tokens {
        return Some(if word.quote_style == Some('"') {
            word.value.clone()
        } else {
            word.value.to_ascii_lowercase()
        });
    }
    let mut name = String::new();
    for token in tokens {
        if matches!(
            token,
            Token::Whitespace(_) | Token::SingleQuotedString(_) | Token::DollarQuotedString(_)
        ) || matches!(token, Token::Word(word) if word.quote_style.is_some())
        {
            return None;
        }
        name.push_str(&token.to_string());
    }
    Some(name.to_ascii_lowercase())
}
