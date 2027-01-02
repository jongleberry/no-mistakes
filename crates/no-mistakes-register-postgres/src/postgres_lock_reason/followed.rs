//! Calls that only hand an executor to a followed helper.
//!
//! The rule judges the helper's SQL where it is written, so such a call gets no
//! advisory of its own, unless some of that SQL is judged nowhere.

use super::options::CompiledOptions;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_engine::lock_inventory::hands_off_to_followed_helper;
use no_mistakes_postgres_rules::lock_reason::is_unresolved_call;
use std::collections::BTreeMap;
use std::path::Path;

mod nowhere;
use nowhere::judged_nowhere;

type Spans = FxHashSet<(u32, u32)>;

#[derive(Default)]
pub(super) struct FileCalls {
    /// Calls with no SQL of their own that get no advisory of their own.
    pub(super) silent: Spans,
    /// Calls that keep an advisory but are not among the file's executor calls.
    /// Only the first helper call of a transaction is recorded there.
    pub(super) unlisted: BTreeMap<(u32, u32), (u32, String)>,
}

#[derive(Default)]
pub(super) struct Followed<'a>(FxHashMap<&'a Path, FileCalls>);

impl<'a> Followed<'a> {
    pub(super) fn collect(
        options: &CompiledOptions,
        sources: &SourceStore,
        facts: &dyn SqlFactContext,
        scanned: &FxHashSet<&'a Path>,
    ) -> Result<Self> {
        if !options.scans_executors() {
            return Ok(Self::default());
        }
        let mut files = Vec::new();
        for &path in scanned {
            let parsed = facts.prepared().ts.get(path);
            if parsed.is_some_and(|file| file.parse_error.is_none()) {
                files.push((path, facts.embedded_sql(path, &options.embedded)?));
            }
        }
        // Calls the rule reports by itself, whatever leads to them.
        let mut reported: FxHashSet<(&Path, (u32, u32))> = FxHashSet::default();
        for &(path, embedded) in &files {
            let helpers = &embedded.inventory_helpers;
            // A route of one call is a hand-off that could not be followed at all.
            let unfollowed: Spans = helpers
                .gap_paths
                .iter()
                .chain(&helpers.unread_paths)
                .filter_map(|route| match route.as_slice() {
                    [(_, span)] => Some(*span),
                    _ => None,
                })
                .collect();
            let listed: Spans = embedded.calls.iter().map(|c| c.execution_range).collect();
            reported.extend(unfollowed.difference(&listed).map(|span| (path, *span)));
            for call in &embedded.calls {
                let span = call.execution_range;
                if is_unresolved_call(call)
                    && (!hands_off_to_followed_helper(call, Some(&helpers.covered_spans))
                        || unfollowed.contains(&span))
                {
                    reported.insert((path, span));
                }
            }
        }
        let mut followed = Self::default();
        for &(path, embedded) in &files {
            let helpers = &embedded.inventory_helpers;
            let mut kept = Spans::default();
            // A route runs from a call here to the place that could not be read.
            for route in helpers.gap_paths.iter().chain(&helpers.unread_paths) {
                let (Some((_, call)), Some((file, end))) = (route.first(), route.last()) else {
                    continue;
                };
                // The call itself cannot be followed, or the place is in a file of
                // the rule that raises no advisory of its own for it. A file
                // outside the rule's scope was left out on purpose.
                if route.len() == 1
                    || (scanned.contains(file.as_path())
                        && !reported.contains(&(file.as_path(), *end)))
                {
                    kept.insert(*call);
                }
            }
            for helper in &embedded.inventory_helper_calls {
                if judged_nowhere(options, sources, facts, scanned, helper) {
                    kept.insert(helper.call.execution_range);
                }
            }
            let listed: Spans = embedded.calls.iter().map(|c| c.execution_range).collect();
            let calls = FileCalls {
                silent: embedded
                    .calls
                    .iter()
                    .filter(|call| {
                        is_unresolved_call(call)
                            && hands_off_to_followed_helper(call, Some(&helpers.covered_spans))
                            && !kept.contains(&call.execution_range)
                    })
                    .map(|call| call.execution_range)
                    .collect(),
                unlisted: kept
                    .difference(&listed)
                    .map(|span| {
                        let line = helpers.call_lines.get(span).copied().unwrap_or(1);
                        let name = helpers.call_names.get(span).cloned().unwrap_or_default();
                        (*span, (line, name))
                    })
                    .collect(),
            };
            followed.0.insert(path, calls);
        }
        Ok(followed)
    }

    pub(super) fn in_file(&self, path: &Path) -> Option<&FileCalls> {
        self.0.get(path)
    }
}
