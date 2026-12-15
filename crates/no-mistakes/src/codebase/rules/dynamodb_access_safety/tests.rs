use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::rules::complexity;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::discover_files_from_visible;
use crate::config::v2::load_v2_config_from_source_store;
use crate::diagnostics::InvocationObserver;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn dynamodb_and_complexity_share_single_ts_parse_across_multiple_applications() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety");
    let root = normalize_path(&base.join("fixture/ts-fail"));
    let cfg_path = normalize_path(&base.join("configs/shared-parse-two-apps.yml"));

    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let visible = session.visible_paths(&root);
    let sources = session
        .existing_sources_for(&root)
        .expect("visible_paths prepares source store");
    let visible_root = visible.paths_for(&root);
    let files = discover_files_from_visible(&root, &[], &visible_root);
    let config = load_v2_config_from_source_store(&root, Some(&cfg_path), &visible_root, &sources)
        .unwrap();

    let scans = super::required_scans(&root, &config, &files, &sources).unwrap();
    let complexity_paths = complexity::required_files(&root, &config, &files, Some(&session)).unwrap();
    let bad_reads = normalize_path(&root.join("src/bad-reads.ts"));
    assert!(scans.contains_key(&bad_reads));
    assert_eq!(scans[&bad_reads].len(), 2);

    let plan = CheckFactPlan {
        dynamodb_access_safety_scans: scans,
        complexity_paths,
        ..Default::default()
    };
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        &root,
        (files.clone(), Vec::new()),
        plan,
        None,
        Arc::clone(&sources),
    );
    let diag = super::diagnostics_prepared(
        &root,
        &config,
        &files,
        Some(&facts),
        &sources,
        Some(&session),
        false,
    )
    .unwrap();

    assert!(diag.findings.iter().any(|f| f.file == "src/bad-reads.ts" && f.line == 18));
    let snapshot = session.work_snapshot();
    assert_eq!(
        snapshot.parse_attempts.get(&bad_reads).copied(),
        Some(1),
        "expected exactly 1 TS parse across 2 dynamodb applications + complexity, got {:?}",
        snapshot.parse_attempts
    );
}
