//! Per-item calls whose function a key picks at run time (`table[key](id)`).
//!
//! A run-time key never proves which member runs, so these calls go through
//! `unanalyzable` and are never ordinary findings. A table whose members are all
//! known and clean stays quiet.
use super::super::config::{exempt, Options, Sinks};
use super::super::{CheckFactMap, DepGraph, NodeId};
use super::{usable_ts, PerItemParamIndex};
use no_mistakes_core::codebase::dependencies::extract::PerItemTableCall;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::config::v2::schema::EffectKindConfig;
use no_mistakes_core::fx::FxHashMap;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod argument;
mod bound;
mod bound_index;
mod callers;
mod changed;
mod emit;
mod foreign;
mod import;
mod judge;
mod member;
mod module;
mod named;
mod parts;
mod passed;
mod passed_inline;
mod read;

pub(in super::super) use callers::Receivers;
pub(super) use changed::{
    has_any_builtin_mutator, has_direct_builtin_mutator, is_reassigned_binding, matches_path,
    record_export_mutations, ExtendedWrite,
};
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
    /// What a parameter supplies. The callers are judged for it.
    passed: Vec<passed::Passed>,
}

/// Table calls with the file of each.
pub(in super::super) type TableCalls<'a> = [(&'a Path, &'a PerItemTableCall)];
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

/// The table calls that can run. The callers of a helper are checked for its
/// table calls even when the rule does not check the helper itself.
pub(in super::super) fn select_table_calls<'a>(
    graph: &DepGraph,
    facts: &'a CheckFactMap,
) -> Vec<(&'a Path, &'a PerItemTableCall)> {
    let mut selected = Vec::new();
    for file in facts.graph_file_universe() {
        let Some(ts) = usable_ts(facts, file) else {
            continue;
        };
        let replaced = graph.replaced_callers(file);
        selected.extend(
            ts.table_calls
                .calls
                .iter()
                .filter(|table| {
                    let call = &table.call;
                    !call.bounded_batch
                        && no_mistakes_core::codebase::dependencies::graph::call_is_reachable(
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
    pub file_indexes: RefCell<FxHashMap<PathBuf, Rc<bound_index::FileTableIndex>>>,
}

impl TableScope<'_> {
    fn file_index(&self, origin: judge::Origin<'_>) -> Rc<bound_index::FileTableIndex> {
        let mut indexes = self.file_indexes.borrow_mut();
        if let Some(found) = indexes.get(origin.file) {
            return Rc::clone(found);
        }
        let built = Rc::new(bound_index::FileTableIndex::build(origin.ts));
        indexes.insert(origin.file.to_path_buf(), Rc::clone(&built));
        built
    }

    /// The calls to report where they stand, and by place in `calls` what the
    /// callers of a helper pass to it.
    pub(in super::super) fn candidates<'c>(
        &self,
        calls: &TableCalls<'c>,
        options: &Options,
        filter: &RulePathFilter,
    ) -> (Vec<TableCandidate<'c>>, Vec<(usize, Vec<passed::Passed>)>) {
        let mut received = Vec::new();
        let candidates = calls
            .iter()
            .enumerate()
            .filter(|(_, (_, table))| {
                !(options.exempt_capped_cursor_page_reads && table.call.capped_cursor_page_read)
                    && !table
                        .caller
                        .as_deref()
                        .is_some_and(|caller| exempt(self.effect, caller))
            })
            .filter_map(|(call, &(file, table))| {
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
                if !choices.passed.is_empty() {
                    received.push((call, std::mem::take(&mut choices.passed)));
                }
                let known =
                    !(choices.unread || choices.sink.is_some() || !choices.nodes.is_empty());
                (!known && filter.is_match(file)).then_some(TableCandidate {
                    file,
                    table,
                    choices,
                })
            })
            .collect();
        (candidates, received)
    }
}
