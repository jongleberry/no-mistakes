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
        if procedural {
            collector.scope_fingerprints();
        }
        let mut calls = Vec::new();
        let mut executed = Vec::new();
        let mut excluded_for = crate::fx::FxHashSet::default();
        let mut unknown_explain = false;
        for item in &parsed {
            executed.clear();
            let walk = crate::statements::walk_executed(&item.statement, &mut executed);
            if walk == crate::statements::ExecutedWalk::Unknown {
                unknown_explain = true;
                continue;
            }
            collector.exclude_non_query_for(
                &item.statement,
                item.policy_start(),
                walk == crate::statements::ExecutedWalk::Executed,
                &mut excluded_for,
            );
            for statement in &executed {
                crate::function_calls::collect(statement, &mut calls);
                collector.collect(statement, item.source.as_deref(), |_| None);
            }
        }
        let unresolved = unknown_explain
            || parsed.iter().any(|item| {
                item.recovery_failure
                    .as_ref()
                    .is_some_and(|failure| failure.statement_unanalyzable)
            })
            || procedural
                && (!prepared.keyword_is_absent(sqlparser::keywords::Keyword::EXECUTE)
                    || collector.has_unprojected_row_lock(&excluded_for, procedural));
        // Advisory calls retain their existing helper and uncertainty handling.
        if unresolved
            || calls
                .iter()
                .any(|call| call.is_builtin_advisory_acquisition())
        {
            self.lock_inventory_unanalyzed.push(wrapper);
            calls.clear();
        }
        self.lock_routine_wrappers.insert(wrapper, calls);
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
            lock.routine_lock_line = lock.line;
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

    /// Match helpers at rule evaluation time because each policy owns its helper list.
    #[doc(hidden)]
    pub fn native_lock_gaps<'a>(
        &'a self,
        matches: impl Fn(&crate::SqlFunctionCallFact) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, usize)> + 'a {
        self.lock_inventory_unanalyzed.iter().copied().chain(
            self.lock_routine_wrappers
                .iter()
                .filter_map(move |(&site, calls)| calls.iter().any(&matches).then_some(site)),
        )
    }

    #[doc(hidden)]
    pub fn lock_parse_failure_sites(&self) -> impl Iterator<Item = (SqlFactSite, usize)> + '_ {
        self.parse_failure_sites()
            .filter(|(site, line)| match site {
                SqlFactSite::ParseFailure(i) => !self
                    .lock_routine_wrappers
                    .contains_key(&(*line, self.parse_failures[*i].column)),
                _ => true,
            })
    }

    #[doc(hidden)]
    pub fn has_native_lock_facts(&self) -> bool {
        !self.parse_failed
            || !self.lock_routine_wrappers.is_empty()
            || self.parse_failures.iter().any(|f| f.procedural_body)
    }

    fn has_unscoped_lock_parse_failure(&self) -> bool {
        self.lock_parse_failure_sites().any(|(site, _)| match site {
            SqlFactSite::ParseFailure(i) => !self.parse_failures[i].procedural_body,
            _ => true,
        })
    }

    #[doc(hidden)]
    pub fn lock_scan_failed(&self) -> bool {
        self.parse_failed
            && self.no_complete_statements
            && (!self.has_native_lock_facts() || self.has_unscoped_lock_parse_failure())
    }
}
