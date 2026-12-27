use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::postgres::{
    package_name, package_root_for_specifier, project_relative_scoped_facts,
};
use crate::codebase::ts_resolver::ImportResolver;
use crate::codebase::ts_source::FileIdMap;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

/// Importers can read any module's declarations and helper bodies until the
/// last projection. Keep the resolved calls and their provenance for rules.
pub(super) fn release_projection_inputs(files: &mut FileIdMap<CheckFileFacts>) {
    use std::sync::Arc;
    let vacant = Arc::new(crate::codebase::postgres::EmbeddedSqlFileFacts::default());
    for (_, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        // Export trust and literal imports have consumed this evidence.
        postgres.importer_evidence = None;
        for index in 0..postgres.embedded_sql.len() {
            let (prior, rest) = postgres.embedded_sql.split_at_mut(index);
            let (first, later) = rest.split_at_mut(1);
            let embedded = &mut first[0].1;
            if prior
                .iter()
                .any(|(_, record)| Arc::ptr_eq(record, embedded))
            {
                continue;
            }
            // Temporarily detach aliases in this file so make_mut can release
            // large programs in place. A separate owner still gets isolation.
            for (_, record) in &mut *later {
                if Arc::ptr_eq(record, embedded) {
                    *record = Arc::clone(&vacant);
                }
            }
            let facts = Arc::make_mut(embedded);
            facts.pending_relative.typed.module = Arc::clone(&vacant.pending_relative.typed.module);
            facts.exported_programs = Default::default();
            facts.exported_helpers = Default::default();
            facts.silent_functions = Default::default();
            facts.exported_constants = Default::default();
            facts.exported_const_records = Default::default();
            facts.imported_record_escapes = Vec::new();
            facts.pending_imported = Vec::new();
            if let Some((_, equal)) = prior.iter().find(|(_, facts)| facts == embedded) {
                *embedded = Arc::clone(equal);
            }
            for (_, record) in later {
                if Arc::ptr_eq(record, &vacant) {
                    *record = Arc::clone(embedded);
                }
            }
        }
    }
}
