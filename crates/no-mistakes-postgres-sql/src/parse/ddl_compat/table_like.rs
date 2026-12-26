//! Preserve PostgreSQL LIKE elements, including options sqlparser does not model.
use sqlparser::ast::ObjectName;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableLikeOptions {
    pub comments: bool,
    pub constraints: bool,
    pub defaults: bool,
    pub generated: bool,
    pub identity: bool,
    pub indexes: bool,
}

struct LikeElement {
    name: ObjectName,
    options: TableLikeOptions,
    start: Location,
    without_options: Range<usize>,
}

struct Elements {
    open: usize,
    close: usize,
    likes: Vec<LikeElement>,
    others: Vec<Range<usize>>,
}

pub(crate) fn copies(tokens: &[TokenWithSpan]) -> Vec<(ObjectName, TableLikeOptions, Location)> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| is_code(token))
        .cloned()
        .collect();
    let Some(elements) = elements(&code) else {
        return Vec::new();
    };
    elements
        .likes
        .into_iter()
        .map(|like| (like.name, like.options, like.start))
        .collect()
}

pub(crate) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let elements = elements(code)?;
    let first = elements.likes.first()?;
    let open = &code[elements.open];
    let close = &code[elements.close];
    let mut rewritten = code[..=elements.open].to_vec();
    rewritten.extend_from_slice(&code[first.without_options.clone()]);
    rewritten.push(close.clone());
    if !elements.others.is_empty() {
        rewritten.push(open.clone());
        for (index, range) in elements.others.into_iter().enumerate() {
            if index > 0 {
                rewritten.push(code[range.start - 1].clone());
            }
            rewritten.extend_from_slice(&code[range]);
        }
        rewritten.push(close.clone());
    }
    rewritten.extend_from_slice(&code[elements.close + 1..]);
    Some(rewritten)
}

fn elements(code: &[TokenWithSpan]) -> Option<Elements> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    if !parser.parse_keyword(Keyword::CREATE) {
        return None;
    }
    let scope = parser.parse_one_of_keywords(&[Keyword::LOCAL, Keyword::GLOBAL]);
    let temporary = parser
        .parse_one_of_keywords(&[Keyword::TEMP, Keyword::TEMPORARY])
        .is_some();
    if scope.is_some() && !temporary {
        return None;
    }
    if !temporary {
        let _ = parser.parse_keyword(Keyword::UNLOGGED);
    }
    if !parser.parse_keyword(Keyword::TABLE) {
        return None;
    }
    let _ = parser.parse_keywords(&[Keyword::IF, Keyword::NOT, Keyword::EXISTS]);
    parser.parse_object_name(false).ok()?;
    let open = code
        .iter()
        .position(|token| token.span.start == parser.peek_token().span.start)?;
    if !parser.consume_token(&Token::LParen) {
        return None;
    }
    let mut likes = Vec::new();
    let mut others = Vec::new();
    let mut start = open + 1;
    let mut depth = 0;
    for (index, token) in code.iter().enumerate().skip(start) {
        match token.token {
            Token::Comma | Token::RParen if depth == 0 => {
                let range = start..index;
                if super::word(&code[start], "LIKE") {
                    likes.push(like_element(code, range)?);
                } else if !range.is_empty() {
                    others.push(range);
                } else {
                    return None;
                }
                if token.token == Token::RParen {
                    return Some(Elements {
                        open,
                        close: index,
                        likes,
                        others,
                    });
                }
                start = index + 1;
            }
            Token::LParen | Token::LBracket => depth += 1,
            Token::RBracket if depth == 0 => return None,
            Token::RParen | Token::RBracket => depth -= 1,
            _ => {}
        }
    }
    None
}

fn like_element(code: &[TokenWithSpan], range: Range<usize>) -> Option<LikeElement> {
    let tokens = &code[range.clone()];
    let mut parser =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens[1..].to_vec());
    let name = parser.parse_object_name(false).ok()?;
    let options_start = parser.peek_token().span.start;
    let end = tokens
        .iter()
        .position(|token| token.span.start == options_start)
        .map_or(range.end, |offset| range.start + offset);
    let mut options = TableLikeOptions::default();
    while let Some(operation) =
        parser.parse_one_of_keywords(&[Keyword::INCLUDING, Keyword::EXCLUDING])
    {
        let include = operation == Keyword::INCLUDING;
        let option = parser.next_token();
        if super::word(&option, "ALL") {
            options = TableLikeOptions {
                comments: include,
                constraints: include,
                defaults: include,
                generated: include,
                identity: include,
                indexes: include,
            };
        } else if super::word(&option, "COMMENTS") {
            options.comments = include;
        } else if super::word(&option, "CONSTRAINTS") {
            options.constraints = include;
        } else if super::word(&option, "DEFAULTS") {
            options.defaults = include;
        } else if super::word(&option, "GENERATED") {
            options.generated = include;
        } else if super::word(&option, "IDENTITY") {
            options.identity = include;
        } else if super::word(&option, "INDEXES") {
            options.indexes = include;
        } else if !["COMPRESSION", "STATISTICS", "STORAGE"]
            .iter()
            .any(|word| super::word(&option, word))
        {
            return None;
        }
    }
    super::expect_end(&mut parser).ok()?;
    Some(LikeElement {
        name,
        options,
        start: tokens[0].span.start,
        without_options: range.start..end,
    })
}

fn is_code(token: &TokenWithSpan) -> bool {
    !matches!(
        token.token,
        Token::Whitespace(_) | Token::SemiColon | Token::EOF
    )
}
