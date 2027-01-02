use super::{Arc, CheckFactPlan, CheckFileFacts, FileIdMap, Path, PathBuf};
use crate::codebase::testing_analysis::vitest_excludes::ResolvedSpreads;
use crate::codebase::ts_source::SourceStore;

#[path = "entrypoints/vitest_spreads.rs"]
mod vitest_spreads;

pub(in crate::codebase::check_facts) fn prepare(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    supplemental_call_sites: &[PathBuf],
    ts: &mut FileIdMap<CheckFileFacts>,
) -> (usize, ResolvedSpreads) {
    let mut supplemental_plan = CheckFactPlan {
        postgres_importer_evidence: plan.needs_sql_importers(),
        playwright_fixture_support: plan.playwright_fixture_support,
        test_reliability_project_lists: plan.test_reliability_project_lists,
        nested_control_paths: Arc::clone(&plan.nested_control_paths),
        shared_pending_id_paths: Arc::clone(&plan.shared_pending_id_paths),
        retry_idempotency: plan.retry_idempotency,
        vitest_default_exclude_paths: Arc::clone(&plan.vitest_default_exclude_paths),
        csp_allowed_origins_paths: Arc::clone(&plan.csp_allowed_origins_paths),
        dynamodb_access_safety_scans: Arc::clone(&plan.dynamodb_access_safety_scans),
        complexity_paths: Arc::clone(&plan.complexity_paths),
        test_reliability_paths: Arc::clone(&plan.test_reliability_paths),
        test_body_paths: Arc::clone(&plan.test_body_paths),
        ..Default::default()
    };
    supplemental_plan.inherit_literal_targets(plan);
    supplemental_plan.require_call_site_paths(supplemental_call_sites);
    let mut count = collect_missing(
        session,
        root,
        sources,
        supplemental_call_sites,
        &supplemental_plan,
        ts,
    );
    if plan.graph_context.literal_properties {
        let mut paths = std::collections::BTreeSet::new();
        for path in plan.graph_context.literal_targets.keys() {
            let Some(sets) = ts.get(path).and_then(|file| file.ts.literal_sets.as_ref()) else {
                continue;
            };
            for field in sets.values().flat_map(|set| &set.exclusions) {
                let target = &field.module;
                if target.starts_with(root)
                    && !ts.contains_key(target)
                    && sources
                        .inventory()
                        .classification_for_path(target)
                        .is_some_and(|kind| kind.target_is_file())
                {
                    paths.insert(target.clone());
                }
            }
        }
        if !paths.is_empty() {
            let paths = paths.into_iter().collect::<Vec<_>>();
            supplemental_plan.require_call_site_paths(&paths);
            count += collect_missing(session, root, sources, &paths, &supplemental_plan, ts);
        }
    }
    let spreads = vitest_spreads::prepare(session, root, sources, &supplemental_plan, ts);
    // Later suppression checks reuse the directives read on the AST's owner.
    for path in plan.test_body_paths.iter() {
        if let Some(found) = ts
            .get(path)
            .and_then(|facts| facts.duplicate_body_directives.as_ref())
        {
            sources.cache_duplicate_body_directives(path, found);
        }
    }
    (count, spreads)
}

fn collect_missing(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    supplemental_call_sites: &[PathBuf],
    plan: &CheckFactPlan,
    ts: &mut FileIdMap<CheckFileFacts>,
) -> usize {
    // Keep the requested spelling as the address of a supplemental read failure.
    let missing: std::collections::BTreeSet<_> = supplemental_call_sites
        .iter()
        .chain(plan.nested_control_paths.iter())
        .chain(plan.shared_pending_id_paths.iter())
        .chain(plan.vitest_default_exclude_paths.iter())
        .chain(plan.csp_allowed_origins_paths.iter())
        .chain(plan.dynamodb_access_safety_scans.keys())
        .chain(plan.complexity_paths.keys())
        .chain(plan.test_reliability_paths.keys())
        .chain(plan.test_body_paths.iter())
        .filter(|path| !ts.contains_key(path))
        .cloned()
        .collect();
    if missing.is_empty() {
        return 0;
    }
    let supplemental = super::collect_fact_map_with_sources(
        session,
        root,
        &missing.into_iter().collect::<Vec<_>>(),
        plan,
        None,
        sources,
    );
    let count = supplemental.len();
    ts.extend(supplemental);
    count
}

pub(in crate::codebase::check_facts) fn project_sql(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    plan: &CheckFactPlan,
    sources: &crate::codebase::ts_source::SourceStore,
    ts: &mut FileIdMap<CheckFileFacts>,
) -> u32 {
    let mut support = FileIdMap::default();
    let evidence = CheckFactPlan {
        imports: plan.needs_executor_exports(),
        postgres_importer_evidence: true,
        ..Default::default()
    };
    // Files outside both views can write exported SQL lists. Request only
    // their importer proof, leaving existing graph and rule facts intact.
    let needs_evidence = crate::codebase::postgres_analysis::hooks().needs_importer_evidence;
    if plan.needs_sql_importers() && ts.values().any(needs_evidence) {
        let missing = sources
            .inventory()
            .paths()
            .iter()
            .filter(|path| super::is_indexable(path) && !ts.contains_key(path))
            .cloned()
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            support = super::collect_fact_map_with_sources(
                session, root, &missing, &evidence, None, sources,
            );
        }
    }
    (crate::codebase::postgres_analysis::hooks().project)(
        session.session,
        root,
        sources,
        plan.query_annotation_catalog.as_deref(),
        ts,
        crate::codebase::postgres_analysis::LiteralSupport {
            facts: support,
            // Type and typeof requests need only the declarations on their resolution path.
            load: &|path| {
                sources.inventory().id_for_path(path)?;
                super::super::collect_helpers::collect_fact_entries_with_sources(
                    session,
                    root,
                    &[path.to_owned()],
                    &evidence,
                    None,
                    sources,
                )
                .pop()
                .map(|(_, facts)| facts)
            },
        },
    )
}
