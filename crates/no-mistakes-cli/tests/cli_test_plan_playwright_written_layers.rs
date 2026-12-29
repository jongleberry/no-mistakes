// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{check_route_and_plan, report_status};

#[test]
fn third_module_writes_keep_imported_fixture_specs_without_route_credit() {
    let case = "playwright-imported-writes";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["changed", "photo"];
    assert_eq!(check["warnings"].as_array().unwrap().len(), 2, "{check}");
    check_route_and_plan(
        case,
        &check,
        "photo",
        &["isolated", "stable", "unchanged"],
        &uncertain,
    );
    let plan = check_route_and_plan(case, &check, "cart", &[], &uncertain);
    assert_selection(&plan, &["changed", "photo"]);
}

fn assert_selection(plan: &serde_json::Value, names: &[&str]) {
    let mut selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    let expected: Vec<_> = names
        .iter()
        .map(|name| format!("specs/{name}.spec.ts"))
        .collect();
    assert_eq!(selected, expected, "{plan}");
}

#[test]
fn third_module_writes_preserve_layer_candidates_until_a_literal_settles_the_base() {
    let case = "playwright-written-layers";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["bothWritten", "mergedWrittenLast", "writtenLast"];
    let settled = ["literalLast", "mergedLiteralLast"];
    let warnings = check["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in uncertain {
        assert!(
            warnings.iter().any(|warning| warning
                .as_str()
                .unwrap()
                .starts_with(&format!("specs/{name}.spec.ts:"))),
            "{warnings:?}"
        );
    }
    for (base, selected) in [
        ("home", &uncertain[1..]),
        ("photo", &uncertain[..]),
        ("cart", &uncertain[..]),
        ("account", &uncertain[..1]),
        ("orders", &uncertain[..1]),
        ("checkout", &settled[..]),
    ] {
        let covered = if base == "checkout" {
            &settled[..]
        } else {
            &[]
        };
        let plan = check_route_and_plan(case, &check, base, covered, &uncertain);
        assert_selection(&plan, selected);
    }
}

#[test]
fn later_base_settles_the_url_but_cannot_restore_a_written_page() {
    let case = "playwright-page-writes";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["localPage", "localUnknown", "remotePage", "remoteUnknown"];
    let warnings = check["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in uncertain {
        assert!(
            warnings.iter().any(|w| w
                .as_str()
                .unwrap()
                .starts_with(&format!("specs/{name}.spec.ts:"))),
            "{warnings:?}"
        );
    }
    let plan = check_route_and_plan(
        case,
        &check,
        "checkout",
        &["localBase", "remoteBase"],
        &uncertain,
    );
    assert_selection(
        &plan,
        &[
            "localBase",
            "localPage",
            "localUnknown",
            "remoteBase",
            "remotePage",
            "remoteUnknown",
        ],
    );
}

#[test]
fn imported_writes_combine_local_initializer_and_sibling_destinations() {
    let case = "playwright-combined-writes";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = [
        "extend-combined",
        "extend-conditional",
        "extend-namespace",
        "extend-replaced",
        "use-combined",
        "use-conditional",
        "use-namespace",
        "use-replaced",
    ];
    assert_eq!(
        check["warnings"].as_array().unwrap().len(),
        uncertain.len(),
        "{check}"
    );
    let stable = ["extend-stable", "use-stable"];
    let photo = check_route_and_plan(case, &check, "photo", &stable, &uncertain);
    assert_selection(
        &photo,
        &[
            "extend-combined",
            "extend-conditional",
            "extend-namespace",
            "extend-stable",
            "use-combined",
            "use-conditional",
            "use-namespace",
            "use-replaced",
            "use-stable",
        ],
    );
    let home = check_route_and_plan(case, &check, "home", &[], &uncertain);
    assert_selection(
        &home,
        &[
            "extend-combined",
            "extend-conditional",
            "use-combined",
            "use-conditional",
            "use-replaced",
        ],
    );
    let cart = check_route_and_plan(case, &check, "cart", &[], &uncertain);
    assert_selection(
        &cart,
        &[
            "extend-combined",
            "extend-namespace",
            "use-combined",
            "use-namespace",
        ],
    );
    let checkout = check_route_and_plan(case, &check, "checkout", &[], &uncertain);
    assert_selection(&checkout, &["extend-replaced", "use-replaced"]);
}

#[test]
fn fixture_writes_through_an_imported_helper_remove_original_route_credit() {
    let case = "playwright-option-helper";
    let edges = report_status(case, &["playwright", "edges", "--json"], 0);
    assert_eq!(edges["edges"], serde_json::json!([]));
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let warnings = check["warnings"]
        .as_array()
        .expect("uncertain fixture chains");
    for spec in ["first", "second"] {
        assert!(
            warnings.iter().any(|warning| warning
                .as_str()
                .is_some_and(|text| text.contains(&format!("specs/{spec}.spec.ts"))
                    && text.contains("fixture chain"))),
            "{check}"
        );
    }
}

#[test]
fn read_only_and_side_effect_modules_preserve_fixture_write_paths() {
    let case = "playwright-option-bridge";
    let edges = report_status(case, &["playwright", "edges", "--json"], 0);
    assert_eq!(edges["edges"], serde_json::json!([]));
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    assert_eq!(check["summary"]["coveredRoutes"], 0);
    let warnings = check["warnings"].as_array().expect("fixture warnings");
    let plan = report_status(
        case,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/original/tools/page.tsx",
            "--format",
            "json",
        ],
        0,
    );
    assert_selection(&plan, &["setup", "side"]);
    for name in ["setup", "side"] {
        let spec = format!("specs/{name}.spec.ts");
        assert!(
            warnings.iter().any(|w| w
                .as_str()
                .is_some_and(|text| text.contains(&spec) && text.contains("fixture chain"))),
            "{check}"
        );
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["file"] == spec && w["type"] == "playwright-navigation-unresolved"),
            "{plan}"
        );
    }
}
