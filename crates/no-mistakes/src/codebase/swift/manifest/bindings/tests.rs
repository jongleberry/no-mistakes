use super::super::{manifest_projection, SwiftManifestDiagnostic};
use super::validate_binding;

#[test]
fn bindings_reject_interpolated_names_in_each_list() {
    for binding in [
        r#""Core\(edition)""#,
        r#""\(edition)Core""#,
        "\"\"\"\nCore\n\"\"\"",
        r#".target(name: "Core\(edition)")"#,
        r#".byName(name: "Core\(edition)")"#,
        r#".product(name: "Core", package: "core\(edition)")"#,
        r#".plugin(name: "Lint\(edition)")"#,
        r#".plugin(name: "Lint", package: "lint" + edition)"#,
    ] {
        for list in ["dependencies", "plugins"] {
            let source = format!(r#".target(name: "Store", {list}: ["Base", {binding}])"#);
            assert_eq!(
                manifest_projection(&source),
                Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration),
                "{list}: {binding}"
            );
        }
    }
    for binding in [
        r#""Core""#,
        r#".plugin(name: "Lint")"#,
        r#".plugin(name: "Lint", package: "lint")"#,
        r#".target(name: "Core", condition: .when(platforms: [.iOS]))"#,
    ] {
        assert_eq!(validate_binding(binding), Ok(()), "{binding}");
    }
}

#[test]
fn comments_in_a_list_do_not_make_it_dynamic() {
    let source = r#".target(name: "Store", dependencies: [
        // The shared module.
        "Core", // Keep this first.
        .target(name: "CoreUI") /* for (iOS) */,
        // "Old\(name)",
    ])"#;
    assert!(manifest_projection(source).is_ok());
}
