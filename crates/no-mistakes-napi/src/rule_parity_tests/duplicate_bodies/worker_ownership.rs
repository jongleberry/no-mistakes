#[test]
fn duplicate_body_review_reports_and_physical_parse_counts_match_across_workers() {
    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    for (case, expected) in [
        (
            "worker-ownership",
            vec![
                ("circle.test.ts", 1),
                ("settings.test.ts", 1),
                ("triangle.test.js", 1),
                ("vitest.config.ts", 1),
            ],
        ),
        (
            "package-mode",
            vec![
                ("new-target.test.js", 2),
                ("wrapper.test.js", 1),
                ("transpiled.test.js", 1),
                ("malformed/wrapper.test.js", 1),
                ("nested/wrapper.test.js", 1),
            ],
        ),
    ] {
        let saved = fixture.parent().unwrap().join("review").join(case);
        let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
        let root = materialized.path();
        let mut reference = None;
        for jobs in [1, 2] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(jobs)
                .build()
                .unwrap();
            for aggregate in [false, true] {
                no_mistakes::ast::begin_parse_count(root);
                let report = pool.install(|| review_report(root, case, aggregate));
                let counts = no_mistakes::ast::finish_parse_count(root);
                for (file, count) in &expected {
                    let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, file);
                    assert_eq!(
                        counts.get(&path),
                        Some(count),
                        "{case}, jobs={jobs}, aggregate={aggregate}: {counts:?}"
                    );
                }
                assert_eq!(
                    &report,
                    reference.get_or_insert_with(|| report.clone()),
                    "{case}, jobs={jobs}, aggregate={aggregate}",
                );
            }
        }
    }
}

fn review_report(root: &std::path::Path, case: &str, aggregate: bool) -> serde_json::Value {
    let parse = |text: String| serde_json::from_str::<serde_json::Value>(&text).unwrap();
    if !aggregate {
        return parse(
            crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
                "root": root, "includeSuppressed": true
            })))
            .unwrap(),
        );
    }
    let query = if case == "worker-ownership" {
        "settings.test.ts"
    } else {
        "transpiled.test.js"
    };
    let output = parse(
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root,
            "reports": [
                { "type": "dependencies", "files": [query], "relationships": ["import"] },
                { "type": "check", "includeSuppressed": true }
            ]
        })))
        .unwrap(),
    );
    output["reports"][1]["result"].clone()
}
