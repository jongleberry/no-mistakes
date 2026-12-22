use super::collect;
use super::findings::origins_from_payload;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::PathBuf;

#[test]
fn absent_payload_returns_empty_origins() {
    let origins = origins_from_payload(None);
    assert!(origins.refs.is_empty());
    assert!(origins.csp_strings.is_empty());
}

#[test]
#[should_panic(expected = "csp-allowed-origins file fact payload")]
fn wrong_payload_type_panics() {
    let wrong: Box<dyn std::any::Any + Send + Sync> = Box::new(0u8);
    let _ = origins_from_payload(Some(wrong.as_ref()));
}

#[test]
fn conditional_policy_collects_branches_once_and_walks_test_requests() {
    let fixture_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/finite-conditionals/src");

    let clean_path = fixture_dir.join("cond-test-csp-clean.ts");
    let clean_src = std::fs::read_to_string(&clean_path).unwrap();
    let alloc = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(
        &clean_path,
        &alloc,
        &clean_src,
        SourceType::from_path(&clean_path).unwrap(),
    );
    assert!(parsed.diagnostics.is_empty());
    let collected = collect(&parsed.program, &clean_src, &clean_path);
    assert_eq!(
        collected.csp_strings,
        vec![
            "connect-src 'self' https://a.example https://b.example",
            "connect-src 'self' https://a.example https://b.example https://c.example",
        ]
    );

    let violation_path = fixture_dir.join("cond-test-violation.tsx");
    let violation_src = std::fs::read_to_string(&violation_path).unwrap();
    let alloc2 = Allocator::default();
    let parsed2 = no_mistakes_ts_facts::ast::parse(
        &violation_path,
        &alloc2,
        &violation_src,
        SourceType::from_path(&violation_path).unwrap(),
    );
    assert!(parsed2.diagnostics.is_empty());
    let collected2 = collect(&parsed2.program, &violation_src, &violation_path);
    assert_eq!(
        collected2.csp_strings,
        vec![
            "connect-src 'self'",
            "img-src 'self'",
            "connect-src 'self'",
            "connect-src 'self'",
        ]
    );
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-local.example"));
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-imported.example"));
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-ws.example"));
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-jsx.example"));
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-nested.example"));
    assert!(collected2
        .refs
        .iter()
        .any(|r| r.origin.host == "evil-test-let.example"));
}
