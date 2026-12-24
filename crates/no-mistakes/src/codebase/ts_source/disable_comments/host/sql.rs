use super::Region;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Location, Token, Tokenizer, Whitespace};

pub(super) fn regions(source: &str) -> Option<Vec<Region>> {
    let mut found = Vec::new();
    collect(source, 0, &mut found)?;
    Some(found)
}

/// A dollar-quoted body is code too, so it is read with the same tokenizer. One in
/// another language may not tokenize and stays plain text.
fn collect(sql: &str, base: usize, found: &mut Vec<Region>) -> Option<()> {
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .ok()?;
    let mut offsets = Offsets::new(sql);
    for token in tokens {
        match &token.token {
            Token::Whitespace(Whitespace::SingleLineComment { .. }) => {
                let start = offsets.at(token.span.start);
                let end = sql[start..].find('\n').map_or(sql.len(), |at| start + at);
                found.push(Region::Comment(base + start..base + end));
            }
            Token::Whitespace(Whitespace::MultiLineComment(_)) => {
                let start = offsets.at(token.span.start);
                let end = offsets.at(token.span.end);
                found.push(Region::Comment(base + start..base + end));
            }
            Token::DollarQuotedString(body) => {
                let start = offsets.at(token.span.start);
                let tag = body.tag.as_ref().map_or(0, String::len) + 2;
                let range = start + tag..start + tag + body.value.len();
                let known = found.len();
                if collect(&sql[range.clone()], base + range.start, found).is_none() {
                    found.truncate(known);
                    found.push(Region::Text {
                        range: base + range.start..base + range.end,
                        audited: true,
                        quotes: true,
                    });
                }
            }
            _ => {}
        }
    }
    Some(())
}

/// Converts the tokenizer's one-based line and character column, in source order.
struct Offsets<'a> {
    sql: &'a str,
    line: u64,
    start: usize,
}

impl<'a> Offsets<'a> {
    fn new(sql: &'a str) -> Self {
        Self {
            sql,
            line: 1,
            start: 0,
        }
    }

    fn at(&mut self, location: Location) -> usize {
        while self.line < location.line {
            let Some(end) = self.sql[self.start..].find('\n') else {
                break;
            };
            self.start += end + 1;
            self.line += 1;
        }
        self.sql[self.start..]
            .char_indices()
            .nth(location.column.saturating_sub(1) as usize)
            .map_or(self.sql.len(), |(at, _)| self.start + at)
    }
}
