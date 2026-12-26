use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn a_correspondence_baseline_matches_after_names_resolve_to_their_declaration() {
    let root = "test-cases/rules/test-correspondence/rust-baselined-re-export";
    let report = assert_saved_fixture_report(
        "test_correspondence_rust_baselined_re_export",
        &[
            case("baselined", root, ".no-mistakes.yml"),
            case("unbaselined", root, "unbaselined.yml"),
        ],
        &[],
        &[],
    );
    let baselined = &report["baselined"];
    assert_eq!(baselined["exitCode"], 0, "{baselined}");
    for list in ["rules", "advisories"] {
        let entries = baselined["report"][list].as_array().unwrap();
        assert!(entries.is_empty(), "{baselined}");
    }
    let findings = report["unbaselined"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{report}");
    for finding in findings {
        assert_eq!(finding["target"], "crates/money/src/lib.rs", "{report}");
    }
}

#[test]
fn a_forbidden_file_is_found_through_a_name_of_the_including_module() {
    let report = assert_saved_fixture_report(
        "forbidden_dependencies_rust_included_fragment",
        &[case(
            "fragment",
            "test-cases/rules/forbidden-dependencies/rust-included-fragment",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = report["fragment"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "src/views/fragments/account.rs");
    assert_eq!(findings[0]["target"], "src/server/session.rs");
}
