use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

pub(super) struct Body {
    pub(super) start: Location,
    pub(super) sql: String,
    origins: Vec<(usize, usize)>,
}

impl Body {
    pub(super) fn source_line(&self, line: usize, column: usize) -> usize {
        let mut offset = 0;
        for text in self.sql.split_inclusive('\n').take(line.saturating_sub(1)) {
            offset += text.chars().count();
        }
        offset += column.saturating_sub(1);
        let index = self.origins.partition_point(|origin| origin.0 <= offset);
        let (start, source_line) = self.origins[index - 1];
        source_line
            + self
                .sql
                .chars()
                .skip(start)
                .take(offset - start)
                .filter(|ch| *ch == '\n')
                .count()
    }
}

fn quoted(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        _ => None,
    }
}

pub(super) fn combine(tokens: &mut Vec<TokenWithSpan>) -> Vec<Body> {
    let mut bodies = Vec::new();
    let mut input = std::mem::take(tokens).into_iter().peekable();
    while let Some(mut token) = input.next() {
        let line = token.span.start.line as usize;
        if let Some(value) = quoted(&token.token) {
            let mut body = Body {
                start: token.span.start,
                sql: value.to_owned(),
                origins: vec![(0, line)],
            };
            while let Some(next) = input
                .peek()
                .filter(|next| next.span.start.line > token.span.end.line)
            {
                let Some(fragment) = quoted(&next.token) else {
                    break;
                };
                body.origins
                    .push((body.sql.chars().count(), next.span.start.line as usize));
                body.sql.push_str(fragment);
                token.span.end = next.span.end;
                input.next();
            }
            token.token = Token::SingleQuotedString(body.sql.clone());
            bodies.push(body);
        } else if let Token::DollarQuotedString(value) = &token.token {
            bodies.push(Body {
                start: token.span.start,
                sql: value.value.clone(),
                origins: vec![(0, line)],
            });
        }
        tokens.push(token);
    }
    bodies
}
