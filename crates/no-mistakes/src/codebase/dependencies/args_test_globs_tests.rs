use super::*;

#[test]
fn configured_root_owns_its_top_level_lib() {
    let roots = vec!["packages/app".to_string()];
    assert!(in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        None
    ));
    // Anything under the package's top-level lib/ is library code, however
    // deep; the main check decides whether it is a suite anyway.
    assert!(in_owning_package_lib(
        "packages/app/lib/src/x_test.dart",
        &roots,
        None
    ));
    assert!(!in_owning_package_lib(
        "packages/app/test/x_test.dart",
        &roots,
        None
    ));
}

#[test]
fn lib_in_a_root_segment_is_not_the_package_lib() {
    let roots = vec!["lib/my_app".to_string()];
    assert!(!in_owning_package_lib(
        "lib/my_app/test/value_test.dart",
        &roots,
        None
    ));
    assert!(in_owning_package_lib(
        "lib/my_app/lib/value_test.dart",
        &roots,
        None
    ));
}

#[test]
fn nearest_manifest_owns_when_unconfigured() {
    assert!(in_owning_package_lib(
        "test/sample_test/lib/x_test.dart",
        &[],
        Some("test/sample_test")
    ));
    assert!(!in_owning_package_lib(
        "test/sample_test/test/x_test.dart",
        &[],
        Some("test/sample_test")
    ));
}

#[test]
fn nested_manifest_wins_over_containing_root() {
    // With only the shallow configured root the file is not in its
    // top-level lib/; the nearer manifest owns the package, so it is.
    let roots = vec!["packages".to_string()];
    assert!(!in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        None
    ));
    assert!(in_owning_package_lib(
        "packages/app/lib/x_test.dart",
        &roots,
        Some("packages/app")
    ));
}

#[test]
fn equivalent_configured_roots_preserve_nested_ownership() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let absolute = root.join("lib/app").to_string_lossy().into_owned();
    for entry in ["./lib/app", "lib/app/.", "lib/other/../app", &absolute] {
        let roots = dart_package_roots(root, &[".".into(), entry.into()]);
        assert!(
            !in_owning_package_lib("lib/app/test/x_test.dart", &roots, None),
            "{entry}"
        );
        assert!(
            in_owning_package_lib("lib/app/lib/x_test.dart", &roots, None),
            "{entry}"
        );
    }
}
