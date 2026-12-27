use super::{BatchCheckFactRequest, FactDemand};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(in crate::codebase::check_facts) fn demands_by_path(
    requests: &[BatchCheckFactRequest],
) -> BTreeMap<PathBuf, Vec<FactDemand>> {
    super::demands_by_path(requests)
}

#[test]
fn sql_importer_evidence_shares_graph_and_supplemental_programs() {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::check_facts::{CheckFactPlan, FamilyPathScope};
    use crate::codebase::ts_source::facts::TsFactPlan;

    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-catalog-counts/selection");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let session = AnalysisSession::disabled();
    let graph = root.join("src/run.ts");
    let supplemental = root.join("omitted/note.ts");
    let request = BatchCheckFactRequest {
        sources: session.visible_paths(&root).source_store_for(&root),
        files: vec![root.join("src/part.ts")],
        graph_files: vec![graph.clone()],
        root,
        plan: CheckFactPlan {
            embedded_sql: true,
            graph: TsFactPlan::imports(),
            test_body_paths: [supplemental.clone()]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .into(),
            ..Default::default()
        },
        playwright: None,
        integration_discovery: FamilyPathScope::All,
    };
    let requests = std::slice::from_ref(&request);
    let mut demands = demands_by_path(requests);
    for path in [&graph, &supplemental] {
        let (_, _, files) = super::collect_demand(
            &session,
            requests,
            path.clone(),
            demands.remove(path).unwrap(),
        )
        .unwrap();
        let file = files[0].as_ref().unwrap();
        assert!(file.postgres().importer_evidence.is_some());
        assert!(file.postgres().embedded_sql.is_empty());
    }
    let maps = super::collect_check_fact_batch_with_session(&session, vec![request]);
    let facts = &maps[0].ts;
    assert!(!facts[&graph].ts.imports.is_empty());
    for path in [graph, supplemental] {
        let postgres = facts[&path].postgres();
        assert!(postgres.importer_evidence.is_none());
        assert!(postgres.embedded_sql.is_empty());
    }
}
