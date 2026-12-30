//! Prove runner and HTTP client imports through explicit runtime re-exports.
use super::{CheckFileFacts, ExportLookup, FileIdMap, FxHashMap, FxHashSet, ImportRef, PathBuf};
use no_mistakes_testing_engine::test_reliability::{playwright_provenance::WrapperCall, Origin};

use super::exports::ExportKey;
use crate::ast::namespace_path::{through, COMPUTED, SEPARATOR};
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::ts_source::facts::react_analysis::ClientKind;
use crate::edge_index::EdgeIndex;

mod clients;
mod members;

type Pending = FxHashSet<(PathBuf, ImportRef, Vec<WrapperCall>)>;
type Clients = Vec<(PathBuf, usize, ImportRef, ClientKind)>;

pub(super) fn collect(files: &FileIdMap<CheckFileFacts>, pending: &mut Pending) -> Clients {
    let mut clients = Vec::new();
    for (path, file) in files {
        for location in &file.test_reliability {
            if matches!(location.origin, Origin::Standard) {
                if let Some(import) = &location.playwright_import {
                    pending.insert((path.to_owned(), import.clone(), Vec::new()));
                }
            }
        }
        let Some(boundary) = &file.server_route_client_boundary else {
            continue;
        };
        for (line, source, name, kind) in &boundary.required_clients {
            let import = ImportRef::new(source, name);
            pending.insert((path.to_owned(), import.clone(), Vec::new()));
            clients.push((path.to_owned(), *line, import, *kind));
        }
        for (line, name, kind) in &boundary.pending_clients {
            let (root, members) = name
                .split_once(SEPARATOR)
                .map_or((name.as_str(), None), |(root, tail)| (root, Some(tail)));
            if let Some(binding) = file
                .ts
                .imported_bindings
                .iter()
                .find(|b| !b.is_type_only && b.local == root)
            {
                let requested = members.map(|tail| through(&binding.imported, tail));
                let import = ImportRef::new(
                    &binding.specifier,
                    requested.as_deref().unwrap_or(&binding.imported),
                );
                pending.insert((path.to_owned(), import.clone(), Vec::new()));
                clients.push((path.to_owned(), *line, import, *kind));
            }
        }
    }
    clients
}

pub(super) fn apply(
    files: &mut FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    lookup: &ExportLookup<'_>,
    relationships: &EdgeIndex<ExportKey, EdgeKind>,
    pending: &Pending,
    clients: Clients,
) {
    let (proven, values) = resolve_exports(files, support, lookup, relationships, pending);
    clients::apply_clients(files, clients, &values);
    let mut visited = FxHashSet::default();
    for (path, _, _) in pending {
        if !visited.insert(path) {
            continue;
        }
        if let Some(file) = files.get_mut(path) {
            if let Some(boundary) = &mut file.server_route_client_boundary {
                boundary.client_call_lines.sort_unstable();
                boundary.client_call_lines.dedup();
            }
            file.test_reliability.retain_mut(|loc| {
                !matches!(loc.origin, Origin::Standard)
                    || loc.playwright_import.take().is_none_or(|import| {
                        proven.get(&(path.clone(), import)).is_some_and(|r| {
                            r.specifier.as_ref() == "bun:test"
                                && matches!(r.name.as_ref(), "it" | "test")
                        })
                    })
            });
        }
    }
}

type Request = (PathBuf, ImportRef);
type Proven = FxHashMap<Request, ImportRef>;
type ClientValues = FxHashMap<Request, Option<(ClientKind, bool)>>;

fn resolve_exports(
    files: &FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    lookup: &ExportLookup<'_>,
    relationships: &EdgeIndex<ExportKey, EdgeKind>,
    pending: &Pending,
) -> (Proven, ClientValues) {
    let mut proven = FxHashMap::default();
    let mut values = FxHashMap::default();
    for (path, import, _) in pending {
        let Some(root) = lookup.local(path, import) else {
            continue;
        };
        let request = (path.clone(), import.clone());
        let mut endpoints = 0;
        let mut value = None;
        let mut unreadable = false;
        let mut converted = false;
        for root in members::candidates(relationships, root) {
            let mut conversions = Vec::new();
            let mut candidate = None;
            for key in lookup.reachable_exports(relationships, &root) {
                let Some(file) = support.get(&key.file).or_else(|| files.get(&key.file)) else {
                    continue;
                };
                if file.parse_error.is_some() {
                    unreadable = true;
                    continue;
                }
                if let Some((source, name)) = file.ts.runtime_reexport(&key.name) {
                    if relationships.forward_neighbors(&key).is_none() {
                        endpoints += 1;
                        let reference = ImportRef::new(source, name);
                        if name == "default" && crate::server_routes::is_client_http_module(source)
                        {
                            candidate = Some((ClientKind::Client, true));
                        }
                        proven.insert(request.clone(), reference);
                    }
                    continue;
                }
                let binding = file
                    .ts
                    .exported_bindings
                    .iter()
                    .find(|b| b.exported == key.name.as_ref());
                if let Some(certain) = super::exports::client::commonjs(file, &key.name) {
                    endpoints += 1;
                    candidate = Some((ClientKind::Client, certain));
                    continue;
                }
                if binding.is_none() && key.name.as_ref() != "default" {
                    continue;
                }
                if let Some(kind) = lookup.factory_result(&key) {
                    conversions.push(kind);
                    continue;
                }
                endpoints += 1;
                let local = binding.map_or(key.name.as_ref(), |b| b.local.as_str());
                if let Some((_, kind, certain)) =
                    file.server_route_client_boundary.as_ref().and_then(|f| {
                        f.client_exports.iter().find(|(name, _, _)| {
                            name == local || (key.name.as_ref() == "default" && name == "default")
                        })
                    })
                {
                    candidate = Some((*kind, *certain));
                }
            }
            converted |= !conversions.is_empty();
            value = super::exports::client::apply_conversions(candidate, &conversions).or(value);
        }
        if converted || endpoints > 1 || unreadable {
            proven.remove(&request);
        }
        if unreadable || ((endpoints > 1 || import.name.contains(COMPUTED)) && value.is_some()) {
            values.insert(request, None);
        } else if value.is_some() {
            values.insert(request, value);
        }
    }
    (proven, values)
}
