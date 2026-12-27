use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn postgres_runs_once_after_frontend_checks_without_reparsing() {
    let saved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/staged-check");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::ast::begin_parse_count(&root);
    let checks = {
        let _guard = crate::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        super::run_all(root.clone(), None, None).unwrap()
    };
    let counts = crate::ast::finish_parse_count(&root);
    for file in [
        "control.tsx",
        "orders.ts",
        "order-lines.ts",
        "db.ts",
        "tx.ts",
    ] {
        assert_eq!(
            counts.get(&root.join("src").join(file)),
            Some(&1),
            "{counts:?}"
        );
    }
    assert_eq!(observer.snapshot().work["check.postgres_graph_stages"], 1);
    for rule in [
        "react-no-nested-buttons-and-links",
        "postgres-held-client-imported-calls",
    ] {
        assert_eq!(
            checks
                .rules
                .iter()
                .filter(|finding| finding.rule == rule)
                .count(),
            1,
            "{:?}",
            checks.rules
        );
    }
}
