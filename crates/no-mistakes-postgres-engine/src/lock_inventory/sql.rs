use super::{
    normalize_whitespace, FileInventory, Gap, LockHelperNames, Occurrence, PARSE_GAP, ROUTINE_GAP,
};
use crate::statements::SqlStatementFileFacts;
use no_mistakes_postgres_sql::SqlFunctionCallFact;

pub(super) const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

pub fn record_sql_statement(
    row: &mut FileInventory,
    statement: &SqlStatementFileFacts,
    helpers: &LockHelperNames,
    source: Option<&str>,
) {
    row.native_scan_failed |= statement.parse_failed && statement.no_complete_statements;
    row.parse_failure_lines
        .extend(statement.parse_failure_sites().map(|(site, line)| {
            if let crate::statements::SqlFactSite::ParseFailure(index) = site {
                statement.parse_failures[index].error_line.unwrap_or(line)
            } else {
                line
            }
        }));
    let mut fingerprinter = SqlGapFingerprinter::new(source);
    record_parse_failures(statement, &mut fingerprinter, &mut row.gaps);
    if !statement.parse_failed {
        row.sites.extend(sql_sites(helpers, statement));
        row.gaps
            .extend(
                statement
                    .lock_inventory_unmatched_advisories
                    .iter()
                    .map(|&(line, column)| Gap {
                        line,
                        reason: ADVISORY_GAP,
                        fingerprint: fingerprinter.fingerprint(line, column),
                    }),
            );
    }
}

fn record_parse_failures(
    statement: &SqlStatementFileFacts,
    fingerprinter: &mut SqlGapFingerprinter<'_>,
    gaps: &mut Vec<Gap>,
) {
    gaps.extend(statement.parse_failure_sites().map(|(site, line)| {
        let column = match site {
            crate::statements::SqlFactSite::ParseFailure(index) => {
                statement.parse_failures[index].column.max(1)
            }
            _ => 1,
        };
        Gap {
            line,
            reason: PARSE_GAP,
            fingerprint: fingerprinter.fingerprint(line, column),
        }
    }));
    gaps.extend(
        statement
            .lock_inventory_unanalyzed
            .iter()
            .map(|&(line, column)| Gap {
                line,
                reason: ROUTINE_GAP,
                fingerprint: fingerprinter.fingerprint(line, column),
            }),
    );
}

struct SqlGapFingerprinter<'a> {
    source: Option<&'a str>,
    tokens: Option<Option<Vec<sqlparser::tokenizer::TokenWithSpan>>>,
}

impl<'a> SqlGapFingerprinter<'a> {
    fn new(source: Option<&'a str>) -> Self {
        Self {
            source,
            tokens: None,
        }
    }

    fn fingerprint(&mut self, line: usize, column: usize) -> String {
        let Some(source) = self.source else {
            return String::new();
        };
        let tokens = self.tokens.get_or_insert_with(|| {
            use sqlparser::dialect::PostgreSqlDialect;
            use sqlparser::tokenizer::Tokenizer;
            Tokenizer::new(&PostgreSqlDialect {}, source)
                .tokenize_with_location()
                .ok()
        });
        if let Some(normalized) = tokens
            .as_deref()
            .and_then(|tokens| sql_statement_tokens_at(tokens, line, column))
        {
            return format!("sql:{normalized}");
        }
        let mut lines = source.lines().skip(line.saturating_sub(1));
        let Some(first_line) = lines.next() else {
            return String::new();
        };
        let byte_col = first_line
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or(first_line.len(), |(index, _)| index);
        let start = first_line[..byte_col].rfind(';').map_or(0, |i| i + 1);
        let mut slice = first_line[start..].to_owned();
        for rest in lines {
            slice.push('\n');
            slice.push_str(rest);
        }
        let statement = slice.split(';').next().unwrap_or(&slice);
        let normalized = normalize_whitespace(statement);
        if normalized.is_empty() {
            String::new()
        } else {
            format!("sql:{normalized}")
        }
    }
}

fn sql_statement_tokens_at(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    column: usize,
) -> Option<String> {
    use sqlparser::tokenizer::Token;
    use std::fmt::Write;

    let pos = (line, column);
    for statement in tokens.split(|token| matches!(token.token, Token::SemiColon)) {
        let mut non_ws = statement
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)));
        let Some(first) = non_ws.next() else {
            continue;
        };
        let last = non_ws.clone().next_back().unwrap_or(first);
        let start_line = first.span.start.line as usize;
        let end = (last.span.end.line as usize, last.span.end.column as usize);
        if line < start_line || line > end.0 || pos > end {
            continue;
        }
        let mut normalized = String::new();
        for token in std::iter::once(first).chain(non_ws) {
            let lexeme = match &token.token {
                Token::Word(word) if word.quote_style.is_none() => word.value.to_ascii_lowercase(),
                other => other.to_string(),
            };
            let lexeme = if !matches!(
                &token.token,
                Token::EscapedStringLiteral(_) | Token::Word(_)
            ) && lexeme.contains("\r\n")
            {
                lexeme.replace("\r\n", "\n")
            } else {
                lexeme
            };
            let _ = write!(normalized, "{}:{lexeme}", lexeme.len());
        }
        return Some(normalized);
    }
    None
}

fn sql_sites<'a>(
    helpers: &'a LockHelperNames,
    statement: &'a SqlStatementFileFacts,
) -> impl Iterator<Item = Occurrence> + 'a {
    statement
        .lock_inventory
        .iter()
        .map(|lock| Occurrence {
            line: lock.line,
            column: lock.column,
            category: lock.category.clone(),
            fingerprint: lock.fingerprint.clone(),
        })
        .chain(
            statement
                .function_calls
                .iter()
                .filter_map(move |call| sql_helper(call, helpers)),
        )
}

pub fn sql_helper(call: &SqlFunctionCallFact, helpers: &LockHelperNames) -> Option<Occurrence> {
    let terminal = call.name_parts.last()?;
    let name = call.name_parts.join(".");
    helpers.matches_sql(&name, terminal).then(|| Occurrence {
        line: call.line,
        column: call.column,
        category: "helper".into(),
        fingerprint: format!("sql:{:?}", call.name_parts),
    })
}
