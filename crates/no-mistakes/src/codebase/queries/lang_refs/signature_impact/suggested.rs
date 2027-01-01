//! The tests that reach a caller, and what unread code could add to them.
use super::super::unread_uses::UnreadUses;
use super::super::view::View;
use super::super::{load, view_meta};
use crate::codebase::symbols::TestSuggestion;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

pub(super) fn collect_suggested_tests(
    view: &View,
    direct_callers: &BTreeMap<PathBuf, usize>,
    via: &[&'static str],
    unread: &mut UnreadUses<'_>,
) -> Vec<TestSuggestion> {
    let reverse = view.reverse_adjacency();
    // Import and namespace edges revisit the same files many times.
    // Borrow their paths and order only the output, not every lookup.
    let mut seen = crate::fx::fx_set();
    let mut queue: VecDeque<(&PathBuf, usize)> = VecDeque::new();
    let mut tests: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for (path, depth) in direct_callers {
        if seen.insert(path) {
            queue.push_back((path, *depth));
        }
    }
    while let Some((current, depth)) = queue.pop_front() {
        if view.is_test_file(current, true) {
            tests
                .entry(current.clone())
                .and_modify(|prev| *prev = (*prev).min(depth))
                .or_insert(depth);
        }
        if let Some(neighbors) = reverse.get(current) {
            for next in neighbors {
                if next != &view.abs_file && seen.insert(next) {
                    queue.push_back((next, depth + 1));
                }
            }
        }
    }
    let nobody = BTreeSet::new();
    for file in seen {
        let known = reverse.get(file).unwrap_or(&nobody);
        let declared = view_meta::declarations(&view.facts, file);
        let names = declared.into_iter().flatten().map(|(name, _, _)| name);
        let names: BTreeSet<_> = names.collect();
        for name in &names {
            unread.add_suggestion(file, name, known);
        }
    }
    let mut out: Vec<TestSuggestion> = tests
        .into_iter()
        .map(|(path, depth)| TestSuggestion {
            file: load::rel(&path, &view.root),
            depth,
            via: via.to_vec(),
        })
        .collect();
    out.sort_by(|a, b| (a.depth, a.file.as_str()).cmp(&(b.depth, b.file.as_str())));
    out
}
