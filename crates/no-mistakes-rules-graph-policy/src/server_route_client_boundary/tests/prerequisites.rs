use super::*;

#[test]
fn incomplete_boundary_sources_follow_actual_configured_route_selection() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check-consumer-isolation"),
    );
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join("boundary.yml")))
            .unwrap();
    let files = [root.join("broken.ts"), root.join("routes/broken.ts")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        files.to_vec(),
        no_mistakes_core::codebase::check_facts::CheckFactPlan {
            server_route_client_boundary: true,
            ..Default::default()
        },
    );
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    session.enable_partial_checks();
    diagnostics_with_facts_for_aggregate_and_session(
        &root,
        &config,
        &facts,
        &sources,
        None,
        true,
        Some(&session),
    )
    .unwrap();
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0]
        .file
        .as_ref()
        .unwrap()
        .ends_with("routes/broken.ts"));
    let mut unrelated = config;
    unrelated.rules[0].include = vec!["broken.ts".to_string()];
    let session = session.scoped_checks();
    diagnostics_with_facts_for_aggregate_and_session(
        &root,
        &unrelated,
        &facts,
        &sources,
        None,
        true,
        Some(&session),
    )
    .unwrap();
    assert!(session.check_failures().is_empty());
}

#[test]
fn standalone_boundary_resolves_global_fetch_bindings() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture("global-fetch"));
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let findings = check(&root, &config).unwrap();
    let mut locations: Vec<_> = findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
    locations.sort_unstable();
    assert_eq!(
        locations,
        [
            ("api/users/client.ts", 5),
            ("api/users/client.ts", 6),
            ("api/users/client.ts", 7),
            ("api/users/client.ts", 8),
            ("api/users/client.ts", 9),
            ("api/users/client.ts", 10),
            ("api/users/client.ts", 11),
            ("api/users/client.ts", 14),
            ("api/users/client.ts", 16),
            ("api/users/client.ts", 17),
            ("api/users/client.ts", 20),
            ("api/users/client.ts", 22),
            ("api/users/client.ts", 23),
            ("api/users/client.ts", 24),
            ("api/users/clients.ts", 4),
            ("api/users/clients.ts", 5),
            ("api/users/imported.ts", 3),
            ("api/users/node-fetch.ts", 3),
            ("api/users/node-fetch.ts", 4),
            ("api/users/required.cjs", 3),
            ("api/users/route.ts", 5),
        ]
    );
}

#[test]
fn standalone_boundary_resolves_global_fetch_constructors() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture(
        "global-fetch-constructors",
    ));
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let findings = check(&root, &config).unwrap();
    let mut locations: Vec<_> = findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
    locations.sort_unstable();
    assert_eq!(
        locations,
        [
            ("api/users/client.ts", 4),
            ("api/users/client.ts", 5),
            ("api/users/client.ts", 7),
            ("api/users/client.ts", 9),
            ("api/users/client.ts", 11),
            ("api/users/client.ts", 12),
            ("api/users/client.ts", 13),
            ("api/users/client.ts", 14),
            ("api/users/client.ts", 15),
            ("api/users/client.ts", 16),
            ("api/users/client.ts", 17),
            ("api/users/client.ts", 18),
            ("api/users/client.ts", 19),
            ("api/users/client.ts", 21),
            ("api/users/client.ts", 24),
            ("api/users/client.ts", 26),
            ("api/users/client.ts", 28),
            ("api/users/client.ts", 30),
            ("api/users/client.ts", 32),
            ("api/users/reassigned-request.ts", 5),
            ("api/users/reassigned-url.ts", 5),
        ]
    );
}
