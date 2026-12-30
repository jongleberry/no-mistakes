use super::fragments::Catalog;
use super::modules::module_lookup;
use super::relevance::reaches_fragment;
use super::tags::has_tagged_query;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::{fx_set, FxHashSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn relevant_files(
    root: &Path,
    catalog: &Catalog<'_>,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    proved: &FxHashSet<&str>,
) -> FxHashSet<PathBuf> {
    let mut pending: Vec<_> = facts
        .graph_file_universe()
        .par_iter()
        .filter(|file| {
            facts.get_ts_facts(file).is_some_and(|ts| {
                (!proved.is_empty() && proved.contains(relative_slash_path(root, file).as_str()))
                    || (!ts.fatal_parse_error
                        && (has_tagged_query(ts, catalog.tags)
                            || reaches_fragment(catalog, graph, facts, file)))
            })
        })
        .cloned()
        .collect();
    let mut visited = fx_set();
    while let Some(file) = pending.pop() {
        if visited.contains(&file) {
            continue;
        }
        if let Some(ts) = facts.get_ts_facts(&file) {
            let mut specifiers = fx_set();
            for (specifier, kind) in
                dependency_specifiers(ts).filter(|operation| specifiers.insert(*operation))
            {
                if let Some(target) = module_lookup(graph, catalog, &file, specifier, kind, false) {
                    pending.push(target);
                }
            }
        }
        visited.insert(file);
    }
    visited
}

fn dependency_specifiers(ts: &TsFileFacts) -> impl Iterator<Item = (&str, ImportKind)> {
    ts.imports
        .iter()
        .filter(|item| {
            !item.computed && !matches!(item.kind, ImportKind::Type | ImportKind::RequireResolve)
        })
        .map(|item| (item.specifier.as_str(), item.kind))
        .chain(
            ts.namespaces
                .created_require_specifiers
                .iter()
                .map(|specifier| (specifier.as_str(), ImportKind::Require)),
        )
        .chain(
            super::tags::imported_bindings_with_kind(ts)
                .filter(|(binding, _)| !binding.is_type_only)
                .map(|(binding, kind)| (binding.specifier.as_str(), kind)),
        )
        .chain(ts.exported_bindings.iter().filter_map(|item| {
            item.specifier
                .as_deref()
                .map(|specifier| (specifier, ImportKind::Static))
        }))
        .chain(
            ts.star_reexport_specifiers
                .iter()
                .map(|specifier| (specifier.as_str(), ImportKind::Static)),
        )
}
