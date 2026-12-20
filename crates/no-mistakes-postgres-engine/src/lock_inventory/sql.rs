use super::{FileInventory, Gap, LockHelperNames, Occurrence, PARSE_GAP, ROUTINE_GAP};
use crate::statements::SqlStatementFileFacts;
use no_mistakes_postgres_sql::SqlFunctionCallFact;

pub(super) const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

pub fn record_sql_statement(
    row: &mut FileInventory,
    statement: &SqlStatementFileFacts,
    helpers: &LockHelperNames,
    source: Option<&str>,
) {
    row.native_scan_failed |= statement.lock_scan_failed();
    row.parse_failure_lines
        .extend(statement.lock_parse_failure_sites().map(|(site, line)| {
            if let crate::statements::SqlFactSite::ParseFailure(index) = site {
                statement.parse_failures[index].error_line.unwrap_or(line)
            } else {
                line
            }
        }));
    let mut fingerprinter = SqlGapFingerprinter::new(source);
    record_parse_failures(statement, helpers, &mut fingerprinter, &mut row.gaps);
    if statement.has_native_lock_facts() {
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
    helpers: &LockHelperNames,
    fingerprinter: &mut SqlGapFingerprinter<'_>,
    gaps: &mut Vec<Gap>,
) {
    gaps.extend(statement.lock_parse_failure_sites().map(|(site, line)| {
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
            .native_lock_gaps(|call| sql_helper(call, helpers).is_some())
            .map(|(line, column)| Gap {
                line,
                reason: ROUTINE_GAP,
                fingerprint: fingerprinter.fingerprint(line, column),
            }),
    );
}

struct SqlGapFingerprinter<'a> {
    source: Option<&'a str>,
    tokens: Option<Vec<sqlparser::tokenizer::TokenWithSpan>>,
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
            use sqlparser::tokenizer::{Token, Tokenizer};
            let mut tokens = Vec::new();
            if Tokenizer::new(&PostgreSqlDialect {}, source)
                .tokenize_with_location_into_buf(&mut tokens)
                .is_err()
            {
                let cut = tokens
                    .iter()
                    .rposition(|token| matches!(token.token, Token::SemiColon))
                    .map_or(0, |index| index + 1);
                tokens.truncate(cut);
            }
            tokens
        });
        if let Some(normalized) = sql_statement_tokens_at(tokens, line, column) {
            return format!("sql:{normalized}");
        }
        super::raw_sql_tail(source, line, column)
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
    for statement in super::split_sql_statements(tokens) {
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
