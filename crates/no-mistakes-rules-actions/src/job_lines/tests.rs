use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/fixture")
        .join(name)
}

#[test]
fn document_location_parse_failure_returns_no_partial_index() {
    for name in ["invalid", "step-sum-empty"] {
        let source =
            std::fs::read_to_string(fixture(name).join(".github/workflows/ci.yml")).unwrap();
        let locations = collect(&source);
        assert_eq!(locations.line("jobs"), 1);
    }
    let source =
        std::fs::read_to_string(fixture("step-sum-scalar-jobs").join(".github/workflows/ci.yml"))
            .unwrap();
    assert_eq!(collect(&source).line("missing"), 2);
}
