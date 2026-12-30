use super::ReverseAnalysis;
use crate::codebase::dependencies::graph::SymbolIndex;
use crate::codebase::queries::shared::{ReversePrepared, Target};

/// Collect the import projection for a prepared group of lightweight-query
/// targets in one request-owned fact pass.
pub(crate) fn collect_target_import_facts(
    owner: &Target,
    targets: &[Target],
) -> crate::codebase::ts_source::facts::TsFactMap {
    let files = targets
        .iter()
        .map(|target| target.abs_file.clone())
        .collect::<Vec<_>>();
    crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
        &owner.session,
        &files,
        crate::codebase::ts_source::facts::TsFactPlan {
            imports: true,
            erased_imports: true,
            resources: true,
            ..Default::default()
        },
        &crate::codebase::ts_source::facts::TsFactContext::default(),
        &owner.sources,
    )
}

impl ReversePrepared {
    pub(crate) fn glob_inputs<'a>(
        &'a self,
        target: &'a Target,
    ) -> crate::codebase::dependencies::graph::GlobMatchInputs<'a> {
        crate::codebase::dependencies::graph::GlobMatchInputs::new(
            &target.root,
            self.tsconfig_catalog.config_for(&target.abs_file),
            Some(&self.tsconfig_catalog),
            &self.graph_files,
        )
    }
}

/// Build the reverse import index for the whole project. Imported files in
/// skipped folders are parsed in further rounds after the first parallel scan.
/// Cheaper than a full `DepGraph` — it only resolves import/re-export edges.
pub(crate) fn build_reverse_analysis(target: &Target) -> anyhow::Result<ReverseAnalysis> {
    build_reverse_analysis_with_plan(
        target,
        crate::codebase::ts_source::facts::TsFactPlan {
            module_reads: true,
            ..Default::default()
        },
    )
}

/// Build reverse-import facts plus explicitly requested query-specific syntax
/// facts in the same project-wide parse pass.
pub(crate) fn build_reverse_analysis_with_plan(
    target: &Target,
    additional_plan: crate::codebase::ts_source::facts::TsFactPlan,
) -> anyhow::Result<ReverseAnalysis> {
    let mut prepared = target.prepare_reverse()?;
    let (facts, omitted_build_output_imports) =
        collect_prepared_reverse_facts(target, &mut prepared, additional_plan)?;
    Ok(finish_reverse_analysis(
        target,
        &prepared,
        facts,
        omitted_build_output_imports,
    ))
}

/// Project prepared reverse facts through the ordinary catalog and record
/// diagnostics, including missing visible Angular resource targets.
pub(crate) fn finish_reverse_analysis(
    target: &Target,
    prepared: &ReversePrepared,
    facts: crate::codebase::ts_source::facts::TsFactMap,
    omitted_build_output_imports: usize,
) -> ReverseAnalysis {
    let index = build_reverse_index_from_prepared(target, prepared, &facts);
    let sources = prepared.graph_files.import_sources(Some(&facts));
    let mut analysis = ReverseAnalysis::from_prepared(index, facts, sources.as_ref(), &target.root);
    analysis
        .diagnostics
        .record_versioned_readers(prepared, target);
    analysis.diagnostics.record_computed_loads(
        &prepared.glob_inputs(target),
        &analysis.facts,
        &target.abs_file,
    );
    analysis
        .diagnostics
        .record_jsdoc_gaps(&analysis.index, &target.abs_file, &target.root);
    analysis
        .diagnostics
        .record_build_output_imports_skipped(omitted_build_output_imports);
    super::record_missing_angular_resource_gaps(
        &prepared.graph_files,
        &analysis.facts,
        &target.root,
        &mut analysis.diagnostics,
    );
    analysis
}

/// Expand component imports (relative and tsconfig path aliases) that are not
/// yet present in `facts` using the ordinary reverse resolver.
pub(crate) fn expand_reverse_components(
    target: &Target,
    prepared: &ReversePrepared,
    facts: &mut crate::codebase::ts_source::facts::TsFactMap,
    plan: crate::codebase::ts_source::facts::TsFactPlan,
) {
    let resolver = crate::codebase::dependencies::graph::GraphImportResolver::new(
        prepared.tsconfig_catalog.config_for(&target.abs_file),
        Some(&prepared.tsconfig_catalog),
        &prepared.graph_files,
        None,
        None,
        &target.session,
    );
    use crate::codebase::ts_source::facts::collect::components;
    let context = crate::codebase::ts_source::facts::TsFactContext::default();
    let expansion = components::expand_missing_with_resolver(components::ExpandMissingRequest {
        seed_paths: prepared.graph_files.indexable(),
        lookup: facts,
        resolver: &resolver,
        workspace: &prepared.workspace,
        visible: &prepared.graph_files,
        session: &target.session,
        plan,
        context: &context,
        sources: &target.sources,
    });
    facts.extend(expansion.extra);
    components::record_expansion_gaps(facts, expansion.gaps);
}

/// Collect the facts of files that no earlier pass of the request has read: all
/// of a query's files, then the skipped ones that their imports admit.
pub(crate) fn collect_reverse_facts(
    target: &Target,
    files: &[std::path::PathBuf],
    plan: crate::codebase::ts_source::facts::TsFactPlan,
) -> crate::codebase::ts_source::facts::TsFactMap {
    crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
        &target.session,
        files,
        plan,
        &crate::codebase::ts_source::facts::TsFactContext::default(),
        &target.sources,
    )
}

/// Collect the full query demand through the existing prepared reverse owner,
/// with the skipped files that the collected imports admit.
pub(crate) fn collect_prepared_reverse_facts(
    target: &Target,
    prepared: &mut ReversePrepared,
    additional_plan: crate::codebase::ts_source::facts::TsFactPlan,
) -> anyhow::Result<(crate::codebase::ts_source::facts::TsFactMap, usize)> {
    let mut plan = crate::codebase::ts_source::facts::TsFactPlan::imports_and_symbols();
    plan.include(additional_plan);
    let facts = collect_reverse_facts(target, prepared.graph_files.indexable(), plan);
    complete_reverse_facts(target, prepared, facts, plan)
}

pub(crate) fn complete_reverse_facts(
    target: &Target,
    prepared: &mut ReversePrepared,
    mut facts: crate::codebase::ts_source::facts::TsFactMap,
    plan: crate::codebase::ts_source::facts::TsFactPlan,
) -> anyhow::Result<(crate::codebase::ts_source::facts::TsFactMap, usize)> {
    let admission = prepared.admit_skipped_imports(target, &facts, plan)?;
    if let Some(admitted) = admission.admitted {
        facts.extend(admitted);
    }
    expand_reverse_components(target, prepared, &mut facts, plan);
    Ok((facts, admission.omitted_build_output_imports))
}

/// Project already-collected facts through the ordinary reverse-query catalog.
/// Callers may share facts with a broader analysis, but the resolver/catalog
/// used for ordinary importer output remains the one prepared by `Target`.
pub(crate) fn build_reverse_index_from_prepared(
    target: &Target,
    prepared: &ReversePrepared,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
) -> SymbolIndex {
    SymbolIndex::build_from_facts_workspace_resolution_cache_and_session(
        prepared.glob_inputs(target),
        facts,
        crate::codebase::dependencies::graph::SymbolIndexWorkspaceProjections {
            workspace: &prepared.workspace,
            created_require: &prepared.runtime_workspace,
        },
        None,
        &target.session,
    )
}
