use crate::codebase::ts_resolver::WorkspaceFallbackResolver;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use loader::Loader;
use no_mistakes_postgres_rules::sql_statement_policy::{plan_evidence::ManifestExport, RULE_ID};
use std::collections::BTreeSet;
use std::path::Path;

mod derive_support;
mod facts;
mod load_kind;
mod loader;
mod mutation;
mod object_values;
mod object_values_spans;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod object_values_tests;

/// Bindings a module writes to, mutates, or hands to a callee, imports included.
pub(crate) fn mutated_bindings(
    program: &oxc_ast::ast::Program<'_>,
) -> std::collections::HashSet<String> {
    mutation::importer_mutated_bindings(program)
}

pub(in crate::codebase::rules) type Scope<'a> = Option<&'a WorkspaceFallbackResolver<'a>>;

pub(super) fn allowed_ids(
    root: &Path,
    sources: &SourceStore,
    scope: Scope<'_>,
    manifests: &[ManifestExport],
) -> Result<BTreeSet<String>> {
    let option = format!("{RULE_ID} option planEvidence.scenarioManifests");
    let mut loader = Loader::new(root, sources, scope, &option);
    let mut allowed = BTreeSet::new();
    for export in manifests {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, export.file());
        let (file, binding) = (export.file(), export.binding());
        loader.top = Some((binding.to_string(), file.to_string()));
        let ids = loader.exported_ids(&path, file, binding)?;
        for id in ids {
            if !valid_scenario_id(&id) {
                anyhow::bail!(
                    "{option}: invalid scenario id `{id}` in binding {binding} in {file}"
                );
            }
            allowed.insert(id);
        }
    }
    Ok(allowed)
}

fn valid_scenario_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
