use super::*;

#[test]
fn aggregate_integration_resolves_a_configured_package_runner_alias() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/framework-project-alias");

    let results = run_all(root, None, None).unwrap();

    assert!(
        results.integration.iter().any(|finding| {
            finding.file == "apps/web/tests/value.impact.ts" && finding.framework == "vitest"
        }),
        "{:#?}",
        results.integration
    );
}
