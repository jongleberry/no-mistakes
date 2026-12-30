//! Prove runner and HTTP client imports through explicit runtime re-exports.
use super::{CheckFileFacts, ExportLookup, FileIdMap, FxHashMap, FxHashSet, ImportRef, PathBuf};
use no_mistakes_testing_engine::test_reliability::{playwright_provenance::WrapperCall, Origin};

type Pending = FxHashSet<(PathBuf, ImportRef, Vec<WrapperCall>)>;
type Clients = Vec<(PathBuf, usize, ImportRef)>;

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
        for (line, name) in &boundary.pending_clients {
            if let Some(binding) = file
                .ts
                .imported_bindings
                .iter()
                .find(|b| !b.is_type_only && b.local == *name && b.specifier.starts_with('.'))
            {
                let import = ImportRef::new(&binding.specifier, &binding.imported);
                pending.insert((path.to_owned(), import.clone(), Vec::new()));
                clients.push((path.to_owned(), *line, import));
            }
        }
    }
    clients
}

pub(super) fn apply(
    files: &mut FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    lookup: &ExportLookup<'_>,
    pending: &Pending,
    clients: Clients,
) {
    let mut proven = FxHashMap::default();
    let mut defaults = FxHashMap::default();
    for (path, import, _) in pending {
        let mut next = lookup.local(path, import);
        let mut seen = FxHashSet::default();
        while let Some(key) = next {
            if !seen.insert(key.clone()) {
                break;
            }
            let Some(file) = support
                .get(&key.file)
                .or_else(|| files.get(&key.file))
                .filter(|f| f.parse_error.is_none())
            else {
                break;
            };
            if key.name.as_ref() == "default" {
                if let Some(certain) = file
                    .server_route_client_boundary
                    .as_ref()
                    .and_then(|f| f.default_client)
                {
                    defaults.insert((path.clone(), import.clone()), certain);
                    break;
                }
            }
            let Some((source, name)) = file.ts.runtime_reexport(&key.name) else {
                break;
            };
            let reference = ImportRef::new(source, name);
            if !source.starts_with('.') {
                proven.insert((path.clone(), import.clone()), reference);
                break;
            }
            next = lookup.local(&key.file, &reference);
        }
    }
    for (path, line, import) in clients {
        let key = (path.clone(), import);
        let Some(boundary) = files
            .get_mut(&path)
            .and_then(|f| f.server_route_client_boundary.as_mut())
        else {
            continue;
        };
        if defaults.get(&key) == Some(&false) {
            boundary
                .unresolved_receivers
                .push((line, "only one branch exports an HTTP client".into()));
        } else if defaults.contains_key(&key)
            || proven.get(&key).is_some_and(|r| {
                r.name.as_ref() == "default"
                    && crate::server_routes::is_client_http_module(&r.specifier)
            })
        {
            boundary.client_call_lines.push(line);
            boundary.client_call_lines.sort_unstable();
            boundary.client_call_lines.dedup();
        }
    }
    let mut visited = FxHashSet::default();
    for (path, _, _) in pending {
        if !visited.insert(path) {
            continue;
        }
        if let Some(file) = files.get_mut(path) {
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
