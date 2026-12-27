use super::{canonical_local_call_target, canonical_local_or_repo_call_target};

#[test]
fn canonical_local_target_excludes_repo_relative_dollar_prefix() {
    assert!(canonical_local_call_target("./.github/workflows/ci.yml"));
    assert!(!canonical_local_call_target("$/.github/workflows/ci.yml"));
    assert!(canonical_local_or_repo_call_target(
        "./.github/workflows/ci.yml"
    ));
    assert!(canonical_local_or_repo_call_target(
        "$/.github/workflows/ci.yml"
    ));
}
