use super::super::{lenient, original_head::SourceLines, LocatedStatement};
use super::{Location, OnceCell, PreparedSql, TokenWithSpan};

impl PreparedSql<'_> {
    pub(crate) fn recover_statements(&self, sql: &str, plans: bool) -> Vec<LocatedStatement> {
        // Retain the lenient tokenizer's original stream only when strict tokenization failed.
        let original = (plans && self.tokens().is_empty()).then_some(&self.recovered_tokens);
        lenient::parse_with_normalized_sources(sql, self.normalized(), false, true, false, |text| {
            let tokens = super::super::unicode::tokenize_escape_continuations(text, false);
            if let Some(original) = original {
                original.get_or_init(|| tokens.clone());
            }
            tokens
        })
    }

    /// Retry only failed statements. Keep separators and native tokens in place
    /// so downstream recovery sees the same program as the strict parser.
    pub fn retry_statements(&mut self, translate: fn(&str) -> Option<PreparedSql<'_>>) -> bool {
        let source = self.normalized();
        if !source.contains('%') || !self.tokens_preserve_source_positions() {
            return false;
        }
        let lines = SourceLines::new(source);
        let tokens = self.tokens();
        let mut output = Vec::new();
        let mut cursor = 0;
        for chunk in lenient::located_chunks(tokens) {
            let start = chunk[0].span.start;
            let end = chunk[chunk.len() - 1].span.end;
            let Some(text) = lines
                .offset(start)
                .zip(lines.offset(end))
                .and_then(|(a, b)| source.get(a..b))
            else {
                continue;
            };
            if !text.contains('%') || PreparedSql::new(text).parse_policy().is_ok() {
                continue;
            }
            let Some(retry) = translate(text).filter(|sql| sql.parse_policy().is_ok()) else {
                continue;
            };
            let index = tokens.partition_point(|token| token.span.start < start);
            output.extend_from_slice(&tokens[cursor..index]);
            output.extend(
                retry
                    .tokens()
                    .iter()
                    .cloned()
                    .map(|token| relocate(token, start)),
            );
            cursor = index + chunk.len();
        }
        if cursor == 0 {
            return false;
        }
        output.extend_from_slice(&tokens[cursor..]);
        self.tokens = OnceCell::from(Ok(output));
        true
    }

    /// If even tokenization fails, retry each lexically isolated fragment.
    pub fn recover_file(
        &self,
        source: &str,
        mapped: bool,
        translate: fn(&str) -> Option<PreparedSql<'_>>,
    ) -> Vec<LocatedStatement> {
        if mapped {
            return self.recover_mapped(source, false);
        }
        if self.tokens().is_empty() && source.contains('%') {
            return lenient::fallback::with_parser(source, |chunk| {
                let mut part = PreparedSql::new(chunk);
                if part.retry_statements(translate) {
                    part.recover_mapped(chunk, true)
                } else {
                    lenient::parse_with_sources(chunk, true, true, false)
                }
            });
        }
        lenient::parse_postgres_sql_lenient_with_sources(source, self.normalized())
    }

    fn recover_mapped(&self, source: &str, fragment: bool) -> Vec<LocatedStatement> {
        lenient::parse_with_normalized_sources(
            source,
            self.normalized(),
            fragment,
            true,
            false,
            |_| self.tokens().to_vec(),
        )
    }
}

fn relocate(mut token: TokenWithSpan, start: Location) -> TokenWithSpan {
    for at in [&mut token.span.start, &mut token.span.end] {
        if at.line == 1 {
            at.column += start.column - 1;
        }
        at.line += start.line - 1;
    }
    token
}
