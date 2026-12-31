use crate::common::{fixture, run, stdout};

fn plan_json(name: &str, changed: &str) -> serde_json::Value {
    let root = fixture(name);
    let output = run(&[
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_tests(report: &serde_json::Value) -> Vec<String> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn nested_go_module_replaced_by_parent_keeps_parent_fallback() {
    for changed in ["sdk/sub/sub.go", "sdk/go.mod"] {
        let report = plan_json("go-nested-module-replace", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
            "{changed}: {report}"
        );
    }

    for changed in ["tools/gen/gen.go", "tools/go.mod"] {
        let report = plan_json("go-nested-module-replace", changed);
        assert_eq!(report["fallback_triggered"], false, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            Vec::<String>::new(),
            "{changed}: {report}"
        );
    }
}

#[test]
fn nested_go_module_in_go_work_keeps_parent_fallback_when_workspace_off() {
    for changed in ["sdk/sub/sub.go", "sdk/go.mod"] {
        let report = plan_json("go-nested-module-gowork", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
            "{changed}: {report}"
        );
    }

    for changed in ["tools/gen/gen.go", "tools/go.mod"] {
        let report = plan_json("go-nested-module-gowork", changed);
        assert_eq!(report["fallback_triggered"], false, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            Vec::<String>::new(),
            "{changed}: {report}"
        );
    }
}
