use super::{located_chunks, parse_with_sources, routine_body, Body, Token, TokenWithSpan};
use crate::lock_inventory::Collector;
use crate::parse::PreparedSql;
use crate::statement_facts::{SqlFactSite, SqlStatementFileFacts};
use std::sync::Arc;

impl SqlStatementFileFacts {
    /// Native files only. Keep wrapper recovery local to lock policies so
    /// unrelated checks still see the original parser diagnostics.
    #[doc(hidden)]
    pub fn project_routine_locks(&mut self, source: &str, tokens: &[TokenWithSpan]) {
        let lines: Vec<_> = source.split_inclusive('\n').collect();
        for chunk in located_chunks(tokens) {
            let Some((start, body, procedural)) = routine_body(chunk, source, &lines) else {
                continue;
            };
            let wrapper = (start.line as usize, start.column as usize);
            self.lock_routine_wrappers.push(wrapper);
            let body_start = (body.start.line as usize, body.start.column as usize);
            self.lock_inventory_unanalyzed
                .retain(|&site| !(wrapper <= site && site < body_start));
            self.collect_body(body, procedural, chunk, wrapper);
        }
        self.lock_inventory
            .sort_by_key(|lock| (lock.line, lock.column));
    }

    fn collect_body(
        &mut self,
        body: Body,
        procedural: bool,
        chunk: &[TokenWithSpan],
        wrapper: (usize, usize),
    ) {
        // DO certification rejects relation access, including the very queries
        // we inventory. Only strip procedural control and keep leaf failures.
        let mut parsed = parse_with_sources(&body.sql, procedural, false, procedural);
        if procedural {
            parsed = super::super::recover::routine_statements(parsed);
        }
        let prepared = PreparedSql::new(&body.sql);
        let mut collector = Collector::new(&prepared, &[], None, false);
        let mut calls = Vec::new();
        for item in &parsed {
            crate::function_calls::collect(&item.statement, &mut calls);
            collector.collect(&item.statement, item.source.as_deref(), |_| None);
        }
        let unresolved = parsed.iter().any(|item| {
            item.recovery_failure
                .as_ref()
                .is_some_and(|failure| failure.statement_unanalyzable)
        }) || procedural
            && !prepared.keyword_is_absent(sqlparser::keywords::Keyword::EXECUTE);
        // Advisory calls retain their existing helper and uncertainty handling.
        if unresolved
            || calls
                .iter()
                .any(|call| call.is_builtin_advisory_acquisition())
        {
            self.lock_inventory_unanalyzed.push(wrapper);
        }
        let locks = collector.finish(std::iter::empty());
        if locks.is_empty() {
            return;
        }
        let prefix = chunk
            .iter()
            .find(|t| t.span.start == body.start)
            .map_or(1, |t| match &t.token {
                Token::DollarQuotedString(value) => {
                    2 + value.tag.as_ref().map_or(0, |tag| tag.chars().count())
                }
                _ => 1,
            });
        let sql: Arc<str> = Arc::from(body.sql.as_str());
        for mut lock in locks {
            lock.in_stored_routine = true;
            lock.routine_statement = Some((
                sql.clone(),
                lock.statement_start_line,
                lock.statement_start_column,
                lock.statement_end_line,
            ));
            let physical = |line, column| {
                let extra = if line == 1 {
                    body.start.column as usize - 1 + prefix
                } else {
                    0
                };
                (body.source_line(line, column), column + extra)
            };
            (lock.line, lock.column) = physical(lock.line, lock.column);
            (lock.statement_start_line, lock.statement_start_column) =
                physical(lock.statement_start_line, lock.statement_start_column);
            lock.statement_end_line = body.source_line(lock.statement_end_line, 1);
            self.lock_inventory.push(lock);
        }
    }

    #[doc(hidden)]
    pub fn lock_parse_failure_sites(&self) -> impl Iterator<Item = (SqlFactSite, usize)> + '_ {
        self.parse_failure_sites()
            .filter(|(site, line)| match site {
                SqlFactSite::ParseFailure(i) => !self
                    .lock_routine_wrappers
                    .contains(&(*line, self.parse_failures[*i].column)),
                _ => true,
            })
    }

    #[doc(hidden)]
    pub fn has_native_lock_facts(&self) -> bool {
        !self.parse_failed
            || !self.lock_routine_wrappers.is_empty()
            || self.parse_failures.iter().any(|f| f.procedural_body)
    }

    #[doc(hidden)]
    pub fn lock_scan_failed(&self) -> bool {
        self.parse_failed && self.no_complete_statements && !self.has_native_lock_facts()
    }
}
