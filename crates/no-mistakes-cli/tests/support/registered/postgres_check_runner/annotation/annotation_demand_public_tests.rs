use no_mistakes_core::benchmark_support::check_json_observed;
use std::path::PathBuf;

const FIXTURE: &str = "helper-tracing-resolved-external-roots";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture")
        .join(FIXTURE)
        .canonicalize()
        .unwrap()
}

#[test]
fn public_check_prunes_external_only_root_and_preserves_the_workspace_finding() {
    let (output, diagnostics) = check_json_observed(&root(), true).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["rules"].as_array().unwrap().len(), 1);
    assert_eq!(report["rules"][0]["file"], "packages/executor.mts");
    assert_eq!(report["rules"][0]["line"], 2);
    // Only actual executor sinks and their prepared importers need evaluation.
    assert_eq!(diagnostics.work["postgres.annotation.modules"], 10);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 4);
}

#[cfg(unix)]
#[test]
fn canonical_workspace_alias_without_exact_inventory_identity_has_no_evaluator_edge() {
    use no_mistakes_core::codebase::ts_resolver::{load_tsconfig, ImportResolver};

    let root = root().with_file_name("helper-tracing-resolved-external-alias");
    let config = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let resolver = ImportResolver::new(&config);
    let target_path = resolver
        .resolve("@workspace/shared", &root.join("entry.mts"))
        .unwrap();
    assert_eq!(
        target_path,
        root.with_file_name("helper-tracing-resolved-external-workspace")
            .join("shared.mts")
    );
    assert_eq!(root.join("linked.mts").canonicalize().unwrap(), target_path);
    let (output, diagnostics) = check_json_observed(&root, true).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["rules"].as_array().unwrap().len(), 1);
    assert_eq!(report["rules"][0]["file"], "linked.mts");
    // Resolver canonical membership alone does not identify a catalog source.
    // The unmatched importer cannot enter the linked executor catalog file.
    assert_eq!(diagnostics.work["postgres.annotation.modules"], 2);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 1);
}
