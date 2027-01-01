use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_fact_batch_with_session, BatchCheckFactRequest, CheckFactPlan, FamilyPathScope,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn sql_importer_evidence_shares_graph_and_supplemental_programs() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-catalog-counts/selection");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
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
                .collect::<BTreeSet<_>>()
                .into(),
            ..Default::default()
        },
        playwright: None,
        integration_discovery: FamilyPathScope::All,
    };
    let maps = collect_check_fact_batch_with_session(&session, vec![request]);
    let facts = &maps[0].ts;
    assert!(!facts[&graph].ts.imports.is_empty());
    for path in [graph, supplemental] {
        assert_eq!(
            no_mistakes_register_postgres::postgres::check_analysis::file::test_support::importer_evidence_summary(&facts[&path]),
            (true, true)
        );
    }
}
