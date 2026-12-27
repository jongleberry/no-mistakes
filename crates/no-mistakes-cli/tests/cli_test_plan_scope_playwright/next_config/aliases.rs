use super::{change_plan, materialize, run_plan};

#[test]
fn next_config_candidates_are_independent_of_proven_page_visits() {
    for (case, expected) in [
        (
            "orchard-links",
            &[
                "specs/away.spec.ts",
                "specs/loop.spec.ts",
                "specs/old.spec.ts",
                "specs/preview.spec.ts",
            ][..],
        ),
        ("orchard-wrapper", &["specs/old.spec.ts"]),
    ] {
        let plan = change_plan(case, "next.config.ts");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["groups"][1]["selected"],
            serde_json::json!(expected),
            "{plan}"
        );

        let fixture = materialize("../test-cases/playwright", case);
        let root = fixture.path().to_str().unwrap();
        let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
        let edges = report["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 1, "{report}");
        assert_eq!(edges[0]["url"], "/old");
        assert_eq!(edges[0]["route"], "/orchard");

        let page = change_plan(case, "app/orchard/page.tsx");
        assert_eq!(
            page["selected_tests"].as_array().unwrap().len(),
            1,
            "{page}"
        );
        assert_eq!(page["selected_tests"][0]["test_file"], "specs/old.spec.ts");
    }
}

#[test]
fn next_config_imported_wrapper_cannot_prove_an_alias() {
    let fixture = materialize("../test-cases/playwright", "orchard-plugin");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    assert_eq!(report["edges"], serde_json::json!([]), "{report}");
    let plan = change_plan("orchard-plugin", "next.config.ts");
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| { warning["type"] == "playwright-next-config-unreadable" }),
        "{plan}"
    );
}
