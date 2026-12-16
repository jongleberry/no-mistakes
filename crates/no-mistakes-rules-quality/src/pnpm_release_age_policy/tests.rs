use super::*;
#[test]
fn lockfile_name_and_selector_helpers() {
    assert_eq!(
        lockfile::package_name_from_lock_key("@acme/core@1.0.0"),
        Some("@acme/core")
    );
    assert_eq!(
        lockfile::package_name_from_lock_key("acme-lib@1.0.0"),
        Some("acme-lib")
    );
    assert!(lockfile::lock_key_matches_selector(
        "demo-temporary-package@9.9.9",
        "demo-temporary-package@9.9.9"
    ));
    assert!(lockfile::lock_key_matches_selector(
        "demo-temporary-package@9.9.9(peer@1)",
        "demo-temporary-package@9.9.9"
    ));
}

#[test]
fn temporary_group_selector_and_timestamp_validation_is_exact() {
    assert!(policy::validation::is_exact_selector(
        "demo-temporary-package@9.9.9"
    ));
    assert!(policy::validation::is_exact_selector(
        "@acme/demo@1.0.0-beta+build"
    ));
    assert!(!policy::validation::is_exact_selector(
        "demo-temporary-package@^9.9.9"
    ));
    assert!(!policy::validation::is_exact_selector("@acme@1.0.0"));
    assert!(!policy::validation::is_exact_selector(
        "demo@temporary@1.0.0"
    ));
    assert!(!policy::validation::is_exact_selector(
        "demo-temporary-package"
    ));

    assert!(policy::validation::is_canonical_timestamp(
        "2027-04-30T23:59:59Z"
    ));
    assert!(policy::validation::is_canonical_timestamp(
        "2027-12-31T00:00:00Z"
    ));
    assert!(!policy::validation::is_canonical_timestamp(
        "2027-04-31T00:00:00Z"
    ));
    assert!(!policy::validation::is_canonical_timestamp(
        "2027-13-01T00:00:00Z"
    ));
}
