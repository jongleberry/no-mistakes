//! Read enum declarations from the SQL tokenizer's valid prefix. Only a DO
//! body contains procedural SQL. Other quoted strings stay opaque.
use super::{SqlEnumDeclaration, SqlQualifiedName};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn collect(sql: &str, line: usize, out: &mut Vec<SqlEnumDeclaration>) {
    let mut pending = vec![(significant(sql), line)];
    while let Some((tokens, line)) = pending.pop() {
        declarations(&tokens, line, out);
        for (index, token) in tokens.iter().enumerate() {
            let rest = &tokens[index + 1..];
            if keyword(token, "DO") {
                let body = match rest {
                    [language, _, body, ..] if keyword(language, "LANGUAGE") => body,
                    [body, ..] => body,
                    _ => continue,
                };
                let Some(text) = literal(body) else { continue };
                pending.push((significant(text), line + body.span.start.line as usize - 1));
            }
        }
    }
}

fn significant(sql: &str) -> Vec<TokenWithSpan> {
    let (mut tokens, _) = crate::parse::lex_postgres_tokens(sql);
    crate::source::adjacent_strings::prepare(&mut tokens);
    tokens.retain(|token| !matches!(token.token, Token::Whitespace(_)));
    tokens
}

fn declarations(tokens: &[TokenWithSpan], line: usize, out: &mut Vec<SqlEnumDeclaration>) {
    for (index, token) in tokens.iter().enumerate() {
        if keyword(token, "CREATE") {
            if let Some((name, body)) = header(&tokens[index + 1..]) {
                out.push(SqlEnumDeclaration {
                    name,
                    line: line + token.span.start.line as usize - 1,
                    labels: labels(body),
                });
            }
        }
    }
}

fn keyword(token: &TokenWithSpan, name: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(name))
}

fn ident(token: &TokenWithSpan) -> Option<String> {
    let Token::Word(word) = &token.token else {
        return None;
    };
    Some(if word.quote_style.is_none() {
        word.value.to_ascii_lowercase()
    } else {
        word.value.clone()
    })
}

fn header(tokens: &[TokenWithSpan]) -> Option<(SqlQualifiedName, &[TokenWithSpan])> {
    let [ty, first, rest @ ..] = tokens else {
        return None;
    };
    if !keyword(ty, "TYPE") {
        return None;
    }
    let (schema, name, rest) = match rest {
        [dot, second, rest @ ..] if dot.token == Token::Period => {
            (Some(ident(first)?), ident(second)?, rest)
        }
        _ => (None, ident(first)?, rest),
    };
    let [as_token, kind, open, body @ ..] = rest else {
        return None;
    };
    (keyword(as_token, "AS") && keyword(kind, "ENUM") && open.token == Token::LParen)
        .then_some((SqlQualifiedName { schema, name }, body))
}

fn literal(token: &TokenWithSpan) -> Option<&str> {
    match &token.token {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        Token::DollarQuotedString(value) => Some(&value.value),
        _ => None,
    }
}

fn labels(body: &[TokenWithSpan]) -> Option<Vec<String>> {
    let mut tokens = body.iter();
    let mut labels = Vec::new();
    loop {
        let next = tokens.next()?;
        if next.token == Token::RParen && labels.is_empty() {
            return Some(labels);
        }
        labels.push(literal(next)?.to_owned());
        match tokens.next()?.token {
            Token::RParen => return Some(labels),
            Token::Comma => {}
            _ => return None,
        }
    }
}
