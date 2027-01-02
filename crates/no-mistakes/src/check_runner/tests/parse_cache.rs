use super::run_all;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn postgres_rules_share_one_prepared_ts_parse() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conflict-ordering/shared-prepared");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);

    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let work = observer.snapshot().work;

    assert!(result.rules.is_empty(), "{:#?}", result.rules);
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        Some(&1),
        "rules must not parse again after the shared extract: {work:#?}"
    );
}
