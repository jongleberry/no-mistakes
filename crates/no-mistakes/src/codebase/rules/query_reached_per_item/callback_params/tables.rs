//! Per-item calls whose function a key picks at run time (`table[key](id)`).
//!
//! A run-time key never proves which member runs, so these calls go through
//! `unanalyzable` and are never ordinary findings. A table whose members are all
//! known and clean stays quiet.
use super::super::config::{exempt, Options, Sinks};
use super::super::{CheckFactMap, DepGraph, NodeId};
use super::{usable_ts, PerItemParamIndex};
use crate::codebase::dependencies::extract::PerItemTableCall;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::schema::EffectKindConfig;
use std::path::Path;

mod bound;
mod changed;
mod emit;
mod foreign;
mod import;
mod judge;
mod member;
mod module;
mod named;
mod read;

pub(super) use changed::{has_any_builtin_mutator, path_prefix, record_export_mutations};
pub(in super::super) use emit::emit_table_calls;

/// Every function that one call can pick.
#[derive(Default)]
struct Choices {
    /// Functions of this repository. The graph says whether they reach a sink.
    nodes: Vec<NodeId>,
    /// A choice that is itself a configured sink.
    sink: Option<String>,
    /// Some choice, or the table itself, could not be read.
    unread: bool,
}

pub(in super::super) struct TableCandidate<'a> {
    file: &'a Path,
    table: &'a PerItemTableCall,
    choices: Choices,
}

impl TableCandidate<'_> {
    pub(in super::super) fn nodes(&self) -> &[NodeId] {
        &self.choices.nodes
    }
}

/// The table calls of the checked files that can run.
pub(in super::super) fn select_table_calls<'a>(
    graph: &DepGraph,
    facts: &'a CheckFactMap,
    filter: &RulePathFilter,
) -> Vec<(&'a Path, &'a PerItemTableCall)> {
    let mut selected = Vec::new();
    for file in facts.graph_file_universe() {
        let Some(ts) = usable_ts(facts, file) else {
            continue;
        };
        if ts.table_calls.calls.is_empty() || !filter.is_match(file) {
            continue;
        }
        let replaced = graph.replaced_callers(file);
        selected.extend(
            ts.table_calls
                .calls
                .iter()
                .filter(|table| {
                    let call = &table.call;
                    !call.bounded_batch
                        && crate::codebase::dependencies::graph::call_is_reachable(
                            ts,
                            call.caller_id,
                            call.offset,
                        )
                        && !call
                            .caller_id
                            .zip(replaced)
                            .is_some_and(|(id, set)| set.contains(&id))
                })
                .map(|table| (file.as_path(), table)),
        );
    }
    selected
}

/// What decides whether a choice counts, for one effect.
pub(in super::super) struct TableScope<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub index: &'a PerItemParamIndex,
    pub sinks: &'a Sinks<'a>,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
}

impl TableScope<'_> {
    pub(in super::super) fn candidates<'c>(
        &self,
        calls: &[(&'c Path, &'c PerItemTableCall)],
        options: &Options,
    ) -> Vec<TableCandidate<'c>> {
        calls
            .iter()
            .filter(|(_, table)| {
                !(options.exempt_capped_cursor_page_reads && table.call.capped_cursor_page_read)
                    && !table
                        .caller
                        .as_deref()
                        .is_some_and(|caller| exempt(self.effect, caller))
            })
            .filter_map(|&(file, table)| {
                let mut choices = judge::judge(self, file, &table.callee);
                if table.call.keyset_page_read {
                    // One read per page: a sink the loop calls itself is bounded.
                    choices.sink = None;
                    choices.unread = false;
                }
                if table.possible_data {
                    // Only a function proves that `find` is the array method.
                    choices.unread = false;
                }
                (choices.unread || choices.sink.is_some() || !choices.nodes.is_empty()).then_some(
                    TableCandidate {
                        file,
                        table,
                        choices,
                    },
                )
            })
            .collect()
    }
}
