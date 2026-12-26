use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::postgres::{
    package_name, package_root_for_specifier, project_relative_scoped_facts,
};
use crate::codebase::ts_resolver::ImportResolver;
use crate::codebase::ts_source::FileIdMap;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn cached_package_root(
    cache: &mut HashMap<String, PathBuf>,
    specifier: &str,
    file: &Path,
    workspace: &IndexedWorkspaceMap,
    resolver: &ImportResolver<'_>,
) -> Option<PathBuf> {
    if let Some(cached) = cache.get(specifier) {
        return Some(cached.clone());
    }
    let package_root = package_root_for_specifier(specifier, file, workspace, |spec, from| {
        resolver.resolve(spec, from)
    });
    remember_package_root(cache, specifier, workspace, package_root)
}

/// Cache a root only when `package_by_name` already named it. A fallback that
/// walked up from one file is not stable for the next importer.
pub(super) fn remember_package_root(
    cache: &mut HashMap<String, PathBuf>,
    specifier: &str,
    workspace: &IndexedWorkspaceMap,
    resolved: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(root) = resolved.clone() {
        if package_name(specifier).is_some_and(|name| workspace.package_by_name(name).is_some()) {
            cache.insert(specifier.to_string(), root);
        }
    }
    resolved
}

pub(super) fn project_packages(
    files: &mut FileIdMap<CheckFileFacts>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    resolver: &ImportResolver<'_>,
) {
    project_forwarded_factories(files, resolver);
    let mut package_roots = HashMap::<String, PathBuf>::new();
    for (path, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        for (options, embedded) in &mut postgres.embedded_sql {
            if embedded.pending_relative.candidates.is_empty()
                && embedded.pending_relative.typed.requests.is_empty()
            {
                continue;
            }
            let package_root = cached_package_root(
                &mut package_roots,
                &options.import_specifier,
                path,
                workspace,
                resolver,
            );
            project_relative_scoped_facts(
                std::sync::Arc::make_mut(embedded),
                package_root.as_deref(),
                |specifier| resolver.resolve(specifier, path),
            );
        }
    }
}

/// A local barrel can forward a configured factory without living inside the
/// package. Use prepared value exports so a same-named local function is ignored.
fn project_forwarded_factories(
    files: &mut FileIdMap<CheckFileFacts>,
    resolver: &ImportResolver<'_>,
) {
    let mut forwarded = Vec::new();
    for (path, file) in &*files {
        for (index, (profile, facts)) in file.postgres().embedded_sql.iter().enumerate() {
            for (owner, candidate) in facts.pending_relative.candidates.iter().enumerate() {
                if !candidate.factory {
                    continue;
                }
                let Some(target) = resolver.resolve(&candidate.specifier, path) else {
                    continue;
                };
                let Some(provider) = files.get(&target) else {
                    continue;
                };
                if provider.ts.exported_bindings.iter().any(|binding| {
                    binding.exported == candidate.imported_name
                        && match &binding.specifier {
                            Some(source) => {
                                no_mistakes_postgres_engine::embedded::scoped_bindings::from_configured_module(source, &profile.import_specifier)
                                    && profile.executor_factory_names.contains(&binding.local)
                            }
                            None => local_factory(provider, profile, &binding.local),
                        }
                }) {
                    forwarded.push((path.to_owned(), index, owner as u32));
                }
            }
        }
    }
    for (path, index, owner) in forwarded {
        let postgres = files
            .get_mut(&path)
            .unwrap()
            .postgres_if_present_mut()
            .unwrap();
        postgres
            .embedded_mut(index)
            .pending_relative
            .typed
            .forwarded_factories
            .insert(owner);
    }
}

fn local_factory(
    provider: &CheckFileFacts,
    profile: &crate::codebase::postgres::EmbeddedSqlOptions,
    local: &str,
) -> bool {
    provider.ts.imported_bindings.iter().any(|import| {
        !import.is_type_only
            && import.local == local
            && no_mistakes_postgres_engine::embedded::scoped_bindings::from_configured_module(
                &import.specifier,
                &profile.import_specifier,
            )
            && profile.executor_factory_names.contains(&import.imported)
    }) || provider
        .postgres()
        .embedded_sql
        .iter()
        .any(|(options, facts)| {
            options == profile
                && facts
                    .pending_relative
                    .typed
                    .factory_wrappers
                    .contains(local)
        })
}

/// Every file keeps its declared types per profile because any importer's proof
/// may need them. Projection was the last reader, so later phases do not hold them.
pub(super) fn release_receiver_types(files: &mut FileIdMap<CheckFileFacts>) {
    // A single placeholder lets us drop duplicate handles without moving the profiles.
    let placeholder = std::cell::LazyCell::new(Arc::default);
    let mut aliases = Vec::new();
    for (_, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        for index in 0..postgres.embedded_sql.len() {
            let (prior, rest) = postgres.embedded_sql.split_at_mut(index);
            let ((_, embedded), later) = rest.split_first_mut().unwrap();
            if *embedded.pending_relative.typed.module != Default::default() {
                // Keep outside owners untouched, but do not copy for other profiles of this file.
                if Arc::strong_count(embedded) > 1 {
                    for (slot, (_, other)) in later.iter_mut().enumerate() {
                        if Arc::ptr_eq(embedded, other) {
                            *other = Arc::clone(&placeholder);
                            aliases.push(slot);
                        }
                    }
                }
                Arc::make_mut(embedded).pending_relative.typed.module = Default::default();
            }
            // Distinct records can become equal after discarding their declared types.
            if let Some((_, equal)) = prior.iter().find(|(_, facts)| facts == embedded) {
                *embedded = Arc::clone(equal);
            }
            for slot in aliases.drain(..) {
                later[slot].1 = Arc::clone(embedded);
            }
        }
    }
}
