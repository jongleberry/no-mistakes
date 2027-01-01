use super::{gitignore_fixture, plan_change, selected};
use serde_json::json;

#[test]
fn local_reader_arguments_select_tests_and_report_unresolved_reads() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/root-reader");
    let plan = |input| plan_change(fixture.path(), "vitest", input);

    for input in [
        "assets/published.tf",
        "assets/second.tf",
        "assets/constant.tf",
    ] {
        let result = plan(input);
        assert_eq!(selected(&result), ["variations.test.ts"], "{result:#}");
        let warnings: Vec<_> = result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| (w["type"].as_str().unwrap(), w["line"].as_u64().unwrap()))
            .collect();
        // Other callers of the export, forwarding and reassignment remain unknown.
        assert_eq!(
            warnings,
            [
                ("dynamic-resource-path", 4),
                ("dynamic-resource-path", 6),
                ("dynamic-resource-path", 12),
            ]
        );
    }

    // An unlinked input alone cannot reach a reader to surface its diagnostic.
    for input in ["assets/forwarded.tf", "assets/ignored.tf"] {
        let result = plan(input);
        assert!(selected(&result).is_empty(), "{result:#}");
        assert_eq!(result["unaccounted_changed_files"], json!([input]));
    }
}
