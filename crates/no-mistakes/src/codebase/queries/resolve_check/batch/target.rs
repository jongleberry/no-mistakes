use super::emit::ImportConfig;
use super::{
    import_rows, module_url_rows, unresolved_glob_alias_rows, ImportRow, Importer,
    ResolveCheckWarning,
};
use crate::codebase::generated_sources::DeclaredOutputs;
use crate::codebase::ts_resolver::{module_url_candidates, ImportResolver, VisiblePathLookup};
use anyhow::Result;

#[expect(clippy::too_many_arguments, reason = "borrowed resolve-check inputs")]
pub(super) fn compute_target(
    target: &super::super::super::shared::Target,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    config: &ImportConfig,
    resolution_visible: &dyn VisiblePathLookup,
    resolver: &ImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ambient: &super::super::classification::AmbientModulesCache,
    declared_outputs: &DeclaredOutputs,
) -> Result<(String, Vec<ImportRow>, Vec<ResolveCheckWarning>)> {
    let importer = Importer {
        file: &target.abs_file,
        tsconfig_path: config.tsconfig_path.as_deref(),
        root: &target.root,
        facts,
        emit: &config.resolution.1,
        role_emit: &config.roles,
        root_dirs: &config.resolution.3,
        sources: &target.sources,
        ambient,
        declared_outputs,
    };
    let (mut rows, warnings) = import_rows(importer, resolver, workspace, resolution_visible);
    rows.extend(unresolved_glob_alias_rows(
        &facts.namespaces.import_meta_globs,
        resolver,
    ));
    rows.extend(module_url_rows(
        &facts.resource_calls,
        &target.abs_file,
        &target.root,
        target.visible_files(),
        declared_outputs,
        |call| module_url_candidates(call, &target.abs_file, resolver, workspace),
    ));
    let file = super::super::super::shared::rel_str(&target.abs_file, &target.root);
    Ok((file, rows, warnings))
}

pub(super) fn target_imports<'a>(
    target: &super::super::super::shared::Target,
    facts: &'a crate::codebase::ts_source::facts::TsFactMap,
) -> Result<&'a crate::codebase::ts_source::facts::TsFileFacts> {
    let facts = facts
        .get(&target.abs_file)
        .ok_or_else(|| anyhow::anyhow!("missing facts for {}", target.abs_file.display()))?;
    if let Some(error) = &facts.operational_error {
        anyhow::bail!("{error}");
    }
    if facts.fatal_parse_error {
        let error = facts
            .parse_error
            .as_deref()
            .unwrap_or("parser panicked without a diagnostic");
        let file = super::super::super::shared::rel_str(&target.abs_file, &target.root);
        anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(file, error));
    }
    Ok(facts)
}
