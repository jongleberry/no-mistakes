use super::*;

use std::collections::BTreeSet;

fn manifests(dirs: &[&str]) -> BTreeSet<String> {
    dirs.iter().map(|dir| dir.to_string()).collect()
}

#[test]
fn configured_root_owns_its_top_level_lib() {
    let roots = vec!["packages/app".to_string()];
    assert!(in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        &BTreeSet::new()
    ));
    // Anything under the package's top-level lib/ is library code, however
    // deep; the main check decides whether it is a suite anyway.
    assert!(in_owning_package_lib(
        "packages/app/lib/src/x_test.dart",
        &roots,
        &BTreeSet::new()
    ));
    assert!(!in_owning_package_lib(
        "packages/app/test/x_test.dart",
        &roots,
        &BTreeSet::new()
    ));
}

#[test]
fn lib_in_a_root_segment_is_not_the_package_lib() {
    let roots = vec!["lib/my_app".to_string()];
    assert!(!in_owning_package_lib(
        "lib/my_app/test/value_test.dart",
        &roots,
        &BTreeSet::new()
    ));
    assert!(in_owning_package_lib(
        "lib/my_app/lib/value_test.dart",
        &roots,
        &BTreeSet::new()
    ));
}

#[test]
fn nearest_manifest_owns_when_unconfigured() {
    let dirs = manifests(&["test/sample_test", "packages/app"]);
    assert!(in_owning_package_lib(
        "test/sample_test/lib/x_test.dart",
        &[],
        &dirs
    ));
    assert!(!in_owning_package_lib(
        "test/sample_test/test/x_test.dart",
        &[],
        &dirs
    ));
}

#[test]
fn longest_root_wins_over_shorter_manifest() {
    // With only the shallow configured root the file is not in its
    // top-level lib/; the nearer manifest owns the package, so it is.
    let roots = vec!["packages".to_string()];
    let dirs = manifests(&["packages/app"]);
    assert!(!in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        &BTreeSet::new()
    ));
    assert!(in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        &dirs
    ));
}

#[test]
fn proven_non_suite_needs_lib_and_no_main() {
    let roots = vec![".".to_string()];
    let no_main = Some("class Value {}\n");
    let with_main = Some("void main() {}\n");
    assert!(dart_proven_non_suite(
        "lib/x_test.dart",
        &roots,
        &BTreeSet::new(),
        no_main
    ));
    assert!(!dart_proven_non_suite(
        "lib/x_test.dart",
        &roots,
        &BTreeSet::new(),
        with_main
    ));
    // An unreadable file is not proof: it stays in the plan.
    assert!(!dart_proven_non_suite(
        "lib/x_test.dart",
        &roots,
        &BTreeSet::new(),
        None
    ));
    assert!(!dart_proven_non_suite(
        "test/x_test.dart",
        &roots,
        &BTreeSet::new(),
        no_main
    ));
}

