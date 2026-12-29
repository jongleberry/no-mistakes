use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn correspondence_origin_unrelated_stars_keep_subject_finding() {
    let root = "test-cases/rules/test-correspondence/stray-stars";
    let report = assert_saved_fixture_report(
        "correspondence_origin_unrelated_stars",
        &[case("stars", root, ".no-mistakes.yml")],
        &[],
        &[],
    );
    let stars = &report["stars"]["report"];
    assert_eq!(stars["rules"][0]["target"], "drel.mts", "{stars}");
    assert_eq!(stars["advisories"], serde_json::json!([]));
}

#[test]
fn correspondence_origin_mutable_export_matches_subject() {
    let root = "test-cases/rules/test-correspondence/mutable-origin";
    let report = assert_saved_fixture_report(
        "correspondence_origin_mutable_export",
        &[case("mutable", root, ".no-mistakes.yml")],
        &[],
        &[],
    );
    let mutable = &report["mutable"]["report"];
    assert_eq!(mutable["advisories"], serde_json::json!([]), "{mutable}");
    assert_eq!(mutable["rules"], serde_json::json!([]));
}

#[test]
fn correspondence_conflict_nested_external_exports() {
    let root = "test-cases/rules/test-correspondence/nested-externals";
    let report = assert_saved_fixture_report(
        "correspondence_conflict_nested_external_exports",
        &[case("nested", root, ".no-mistakes.yml")],
        &[],
        &[],
    );
    let nested = &report["nested"]["report"];
    assert_eq!(
        nested["advisories"][0]["file"], "brina.test.mts",
        "{nested}"
    );
    assert_eq!(nested["advisories"][1]["file"], "kelvo.test.mts");
    assert_eq!(nested["rules"][0]["target"], "torvi.mts");
}

#[test]
fn correspondence_conflict_namespace_member() {
    let root = "test-cases/rules/test-correspondence/namespace-conflict";
    let report = assert_saved_fixture_report(
        "correspondence_conflict_namespace_member",
        &[case("namespace", root, ".no-mistakes.yml")],
        &[],
        &[],
    );
    let namespace = &report["namespace"]["report"];
    assert_eq!(namespace["rules"], serde_json::json!([]), "{namespace}");
    assert_eq!(namespace["advisories"][0]["target"], "unanalyzable");
}
