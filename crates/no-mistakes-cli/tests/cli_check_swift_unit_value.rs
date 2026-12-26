use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

/// `unit` holds `()` in every ordinary place, and `void` is the same code with `Void()`.
#[test]
fn swift_unit_value_check_json_snapshot() {
    let case = |name: &'static str| {
        let root = rules_path("swift-unit-value", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    };
    let broken = rules_path("swift-unit-value", "broken", "");
    let reports = assert_saved_fixture_report(
        "swift_unit_value",
        &[
            case("unit"),
            case("void"),
            case("broken"),
            // Swift and C#: the parser adds the missing name without showing it.
            case("missing-name"),
            // Only the grammar finds the comments after the raw string.
            case("directives"),
            ("broken_scan", broken.clone(), broken.join("scan.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["unit"], reports["void"]);
}
