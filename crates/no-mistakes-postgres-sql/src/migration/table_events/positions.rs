use super::transactions::{self, Marker};
use crate::migration::dynamic::execution::RollbackableBlocks;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod coordinates;
mod do_blocks;
mod foreign;
mod procedural;
use coordinates::{object_name, word, OrderIndex};
use do_blocks::CatalogGuard;
use foreign::ForeignEvents;

/// Lexical statement ordinals retain ordering even when lenient ASTs lose spans.
#[derive(Default)]
pub(crate) struct Positions(
    BTreeMap<(String, String), VecDeque<Vec<usize>>>,
    BTreeMap<Vec<usize>, bool>,
    Vec<Marker>,
    OrderIndex,
    ForeignEvents,
    BTreeMap<usize, RollbackableBlocks>,
    BTreeSet<usize>,
    BTreeMap<Vec<usize>, CatalogGuard>,
    BTreeSet<usize>,
);

impl Positions {
    pub(crate) fn new(sql: &str, procedural_body: bool) -> Self {
        let mut positions = Self::default();
        let normalized = crate::parse::normalize_copy_data_for_tokens(sql);
        let tokens = crate::parse::unicode::tokenize_raw_unicode(&normalized);
        for (ordinal, statement) in tokens
            .split(|token| matches!(token.token, Token::SemiColon))
            .enumerate()
        {
            let code: Vec<_> = statement
                .iter()
                .filter(|token| !matches!(token.token, Token::Whitespace(_)))
                .collect();
            if let Some(marker) = transactions::parse(&code, vec![ordinal]) {
                positions.2.push(marker);
            }
            positions.4.record(&code, ordinal, procedural_body);
            positions.record(&code, &[ordinal]);
            positions.3.insert_statement(ordinal, &code);
            if code.first().is_some_and(|token| word(token, "DO")) {
                positions.record_do_block(&code, ordinal, !procedural_body);
            }
        }
        positions
            .4
            .retain_top_level(&tokens, &positions.3, &mut positions.5);
        positions
    }

    pub(super) fn take(&mut self, kind: &str, table: &str) -> Vec<usize> {
        self.0
            .get_mut(&(kind.to_string(), table.to_string()))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| vec![usize::MAX])
    }

    pub(super) fn line(&self, order: &[usize]) -> usize {
        self.3.get(order).map_or(0, |position| position.0)
    }

    pub(super) fn column(&self, order: &[usize]) -> usize {
        self.3.get(order).map_or(0, |position| position.1)
    }

    pub(in super::super) fn statement_order_at(
        &self,
        line: usize,
        column: usize,
        fallback_ordinal: usize,
    ) -> Vec<usize> {
        self.3
            .find((line, column))
            .unwrap_or_else(|| vec![fallback_ordinal])
    }

    pub(in super::super) fn executed(&self, order: &[usize]) -> bool {
        !self.1.contains_key(order)
    }

    pub(in crate::migration) fn catalog_guard(&self, order: &[usize]) -> Option<&CatalogGuard> {
        self.7.get(order)
    }

    pub(in crate::migration) fn drop_may_roll_back(&self, order: &[usize]) -> bool {
        matches!(order, [outer, inner, ..] if self.8.contains(outer)
            && !self.5.get(outer).is_some_and(|blocks| blocks.contains(*inner)))
    }

    pub(in super::super) fn conditional(&self, order: &[usize]) -> bool {
        self.1.get(order).copied() == Some(true)
    }

    pub(in super::super) fn project_facts(
        &self,
        facts: &mut crate::SqlSchemaFileFacts,
        expire_autocommit: bool,
    ) {
        transactions::project_routine_drops(
            &mut facts.unanalyzable_statements,
            &self.2,
            |pos| self.3.exact_order(pos),
            expire_autocommit,
        );
        facts.unanalyzable_statements.sort_by_key(|item| item.line);
        facts
            .table_events
            .sort_by(|l, r| l.source_order().cmp(r.source_order()));
        self.4.project(facts);
        self.mark_do_rollback(&mut facts.schema_events);
        facts.schema_events.sort_by(|l, r| {
            l.source_order
                .cmp(&r.source_order)
                .then(l.line.cmp(&r.line))
        });
        facts.rolled_back_table_events = transactions::project_table_events(
            &mut facts.table_events,
            &facts.schema_events,
            &self.2,
            |order| (self.line(order), self.column(order)),
            |ordinal| self.3.statement_end(ordinal),
            expire_autocommit,
        );
        transactions::retain_schema_events(&mut facts.schema_events, &self.2, expire_autocommit);
    }

    fn record(&mut self, tokens: &[&TokenWithSpan], order: &[usize]) {
        for (at, token) in tokens.iter().enumerate() {
            let kind = if word(token, "CREATE") {
                "CREATE"
            } else if word(token, "ALTER") {
                "ALTER"
            } else if word(token, "DROP") {
                "DROP"
            } else {
                continue;
            };
            let mut cursor = at + 1;
            while tokens.get(cursor).is_some_and(|token| {
                ["GLOBAL", "LOCAL", "TEMP", "TEMPORARY", "UNLOGGED"]
                    .iter()
                    .any(|value| word(token, value))
            }) {
                cursor += 1;
            }
            if !tokens.get(cursor).is_some_and(|token| word(token, "TABLE")) {
                continue;
            }
            cursor += 1;
            while tokens.get(cursor).is_some_and(|token| {
                ["IF", "NOT", "EXISTS", "ONLY"]
                    .iter()
                    .any(|value| word(token, value))
            }) {
                cursor += 1;
            }
            loop {
                let (name, next) = object_name(tokens, cursor);
                if name.is_empty() {
                    break;
                }
                self.0
                    .entry((kind.to_string(), name))
                    .or_default()
                    .push_back(order.to_vec());
                cursor = next;
                if kind != "DROP"
                    || !tokens
                        .get(cursor)
                        .is_some_and(|token| matches!(token.token, Token::Comma))
                {
                    break;
                }
                cursor += 1;
            }
        }
    }
}
