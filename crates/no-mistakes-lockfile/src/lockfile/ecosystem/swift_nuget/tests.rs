use super::super::super::validate::validate_for_planning;
use super::super::super::{
    detect_manager, detect_planning_manager, diff, packages_for_diff, PackageManager,
    ResolutionKind,
};
use super::{parse_nuget, parse_nuget_checked, parse_swift, parse_swift_checked};
use crate::test_support::{expect_package as expect, fixture_text};

fn swift_fixture(name: &str) -> String {
    fixture_text(format!("fixtures/lockfile/swift-resolved/{name}"))
}

fn nuget_fixture(name: &str) -> String {
    fixture_text(format!("fixtures/lockfile/nuget-lock/{name}"))
}

#[test]
fn detects_swift_and_nuget_without_marking_them_js_planning_managers() {
    assert_eq!(
        detect_manager("Package.resolved"),
        Some(PackageManager::Swift)
    );
    assert_eq!(
        detect_manager("packages.lock.json"),
        Some(PackageManager::Nuget)
    );
    assert_eq!(
        detect_manager("packages.net8.0.lock.json"),
        Some(PackageManager::Nuget)
    );
    assert_eq!(detect_manager("packages..lock.json"), None);
    assert_eq!(PackageManager::Swift.as_str(), "swift");
    assert_eq!(PackageManager::Nuget.as_str(), "nuget");
    assert_eq!(detect_planning_manager("Cargo.lock"), None);
    assert_eq!(detect_planning_manager("Package.resolved"), None);
    assert_eq!(detect_planning_manager("packages.lock.json"), None);
}

#[test]
fn swift_resolved_parses_kinds_diffs_and_rejects_invalid_schemas() {
    let base = parse_swift_checked(&swift_fixture("base.resolved")).unwrap();
    let head = packages_for_diff(PackageManager::Swift, &swift_fixture("head.resolved")).unwrap();
    assert_eq!(parse_swift(&swift_fixture("base.resolved")), base);
    expect(
        &base,
        "alpha-git",
        "1.0.0",
        "[\"https://example.invalid/alpha-git.git\",\"rev-1\",\"\",\"\"]",
        ResolutionKind::Git,
    );
    expect(
        &base,
        "beta-reg",
        "2.0.0",
        "[\"https://example.invalid/beta-reg\",\"\",\"\",\"chk-1\"]",
        ResolutionKind::Registry,
    );
    expect(
        &base,
        "gamma-other",
        "1.0.0",
        "[\"https://example.invalid/gamma\",\"\",\"\",\"\"]",
        ResolutionKind::Other,
    );
    let changes = diff(&base, &head);
    assert_eq!(changes.added, ["added-pkg"]);
    assert_eq!(changes.removed, ["removed-pkg"]);
    assert_eq!(changes.changed, ["alpha-git"]);

    assert!(
        packages_for_diff(PackageManager::Swift, &swift_fixture("malformed.resolved")).is_err()
    );
    assert!(packages_for_diff(
        PackageManager::Swift,
        &swift_fixture("unsupported.resolved")
    )
    .is_err());
    assert!(parse_swift(&swift_fixture("malformed.resolved")).is_empty());
    assert_eq!(
        validate_for_planning(PackageManager::Swift, "{")
            .unwrap_err()
            .kind,
        "lockfile-swift-malformed"
    );
    assert_eq!(
        validate_for_planning(PackageManager::Swift, "{\"version\":99,\"pins\":[]}")
            .unwrap_err()
            .kind,
        "lockfile-swift-unsupported-schema"
    );
}

#[test]
fn nuget_lock_canonicalizes_key_order_and_rejects_invalid_schemas() {
    let base = parse_nuget_checked(&nuget_fixture("base.json")).unwrap();
    let reordered =
        packages_for_diff(PackageManager::Nuget, &nuget_fixture("reordered.json")).unwrap();
    let head = packages_for_diff(PackageManager::Nuget, &nuget_fixture("head.json")).unwrap();
    assert_eq!(parse_nuget(&nuget_fixture("base.json")), base);
    assert_eq!(base, reordered);
    assert!(diff(&base, &reordered).is_empty());
    assert_eq!(
        base.iter()
            .find(|pkg| pkg.name == "net8.0:Local")
            .unwrap()
            .kind,
        ResolutionKind::Workspace
    );
    assert_eq!(
        base.iter()
            .find(|pkg| pkg.name == "net8.0:Alpha")
            .unwrap()
            .kind,
        ResolutionKind::Registry
    );
    let changes = diff(&base, &head);
    assert_eq!(changes.added, ["net8.0:Added"]);
    assert_eq!(changes.removed, ["net8.0:Removed"]);
    assert_eq!(changes.changed, ["net8.0:Alpha"]);

    assert!(packages_for_diff(PackageManager::Nuget, &nuget_fixture("malformed.json")).is_err());
    assert!(packages_for_diff(PackageManager::Nuget, &nuget_fixture("unsupported.json")).is_err());
    assert!(parse_nuget(&nuget_fixture("malformed.json")).is_empty());
    assert_eq!(
        validate_for_planning(PackageManager::Nuget, "{")
            .unwrap_err()
            .kind,
        "lockfile-nuget-malformed"
    );
    assert_eq!(
        validate_for_planning(
            PackageManager::Nuget,
            "{\"version\":99,\"dependencies\":{}}"
        )
        .unwrap_err()
        .kind,
        "lockfile-nuget-unsupported-schema"
    );
}
