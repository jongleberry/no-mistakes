use super::expand_constants;
use crate::swift_api;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-manifest-constant-names/fixture")
}

#[test]
fn targets_named_by_constants_are_covered() {
    let report = swift_api::analyze_project(&root(), None).expect("analyze constant names");
    for (changed, expected) in [
        (
            "Sources/Core/Core.swift",
            vec!["CoreTests", "FeatureProfileTests", "LoginTests"],
        ),
        ("Sources/Login/LoginForm.swift", vec!["LoginTests"]),
        (
            "Sources/FeatureProfile/ProfileCard.swift",
            vec!["FeatureProfileTests"],
        ),
    ] {
        let targets = report.test_targets(changed);
        let names: Vec<_> = targets.iter().map(|row| row.target.as_str()).collect();
        assert_eq!(names, expected, "{changed}");
    }
}

#[test]
fn only_certain_and_complete_values_are_expanded() {
    let source = std::fs::read_to_string(root().join("Package.swift")).expect("read manifest");
    let expanded = expand_constants(&source);
    for text in [
        r#".library(name: "Login", targets: ["Login"])"#,
        r#".testTarget(name: "LoginTests", dependencies: [.byName(name: "Login")])"#,
        r#".target(name: "FeatureProfile", dependencies: ["Core"])"#,
        r#".testTarget(name: "FeatureProfileTests", dependencies: [.target(name: "FeatureProfile")])"#,
        r#".target(name: "Reports", "#,
        r#".target(name: "Wishlist", "#,
        // Kept: a `var`, a name with two values, a part of a longer expression,
        // a parameter or local name that hides the constant, a path, and a text
        // that is too long for a name.
        ".target(name: search, ",
        ".target(name: storage, ",
        ".target(name: login.uppercased(), ",
        ".target(name: prefix - login, ",
        ".target(name: Names.cart, ",
        ".target(name: login, dependencies: [\"Core\"])\n}",
        "path: login)",
        ".append(.target(name: login))",
        ".target(name: wider, ",
        ".target(name: widest, ",
    ] {
        assert!(expanded.contains(text), "{text} not in {expanded}");
    }
    assert!(matches!(expand_constants(&expanded), Cow::Borrowed(_)));
}
