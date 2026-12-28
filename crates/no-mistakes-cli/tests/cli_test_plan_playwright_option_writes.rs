// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::super::report_status;

#[test]
fn imported_options_follow_module_writes_and_warn_on_indirect_changes() {
    let report = report_status(
        "playwright-option-writes",
        &["playwright", "check", "--json"],
        1,
    );
    let routes = report["routes"].as_array().unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    for receiver in ["native", "extended"] {
        for (name, expected) in [
            ("initial", Some("/cart/tools")),
            ("updated", Some("/cart/tools")),
            ("clean", Some("/photo/tools")),
            ("locale", Some("/photo/tools")),
            ("shadow", Some("/photo/tools")),
            ("stale", None),
            ("runtime", None),
            ("assignedAlias", None),
            ("conditional", None),
            ("attempt", None),
            ("loop", None),
            ("nested", None),
            ("assign", None),
            ("alias", None),
            ("computed", None),
            ("removed", None),
            ("chained", None),
            ("guard", None),
            ("dynamic", None),
            ("lookup", None),
            ("selected", None),
            ("destination", None),
            ("argument", None),
            ("imported", None),
            ("importLocale", Some("/photo/tools")),
            ("inner", None),
            ("writer", None),
            ("keyWriter", Some("/photo/tools")),
            ("keyed", Some("/photo/tools")),
            ("pageKey", None),
        ] {
            let file = format!("specs/{receiver}-{name}.spec.ts");
            let actual: Vec<_> = routes
                .iter()
                .filter(|r| r["tests"].as_array().unwrap().iter().any(|s| s == &file))
                .map(|r| r["route"].as_str().unwrap())
                .collect();
            assert_eq!(actual, expected.into_iter().collect::<Vec<_>>(), "{file}");
            let count = warnings
                .iter()
                .filter(|w| w.as_str().unwrap().starts_with(&format!("{file}:")))
                .count();
            assert_eq!(count, usize::from(expected.is_none()), "{file}");
        }
    }
    let file = "specs/native-opaque-inner.spec.ts";
    assert!(
        !routes.iter().any(|r| r["tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == file)),
        "{file} coverage"
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().unwrap().starts_with(&format!("{file}:"))),
        "{file} warning"
    );
}

#[test]
fn possible_bases_keep_their_plan_edges_and_warn_without_claiming_coverage() {
    let plan = super::super::report_for(
        "playwright-option-writes",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/cart/tools/page.tsx",
            "--json",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false);
    for receiver in ["native", "extended"] {
        for name in ["initial", "updated", "stale", "inner"] {
            let file = format!("specs/{receiver}-{name}.spec.ts");
            assert!(
                plan["selected_tests"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["test_file"] == file),
                "{file} in {plan}"
            );
            assert_eq!(
                plan["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| w["file"] == file),
                matches!(name, "stale" | "inner"),
                "{file} in {plan}"
            );
        }
    }
    let file = "specs/native-opaque-inner.spec.ts";
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["test_file"] == file),
        "{file} in {plan}"
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["file"] == file),
        "{file} in {plan}"
    );
    let photo_plan = super::super::report_for(
        "playwright-option-writes",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/photo/tools/page.tsx",
            "--json",
        ],
    );
    assert!(
        photo_plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["test_file"] == file),
        "{file} in {photo_plan}"
    );
}
