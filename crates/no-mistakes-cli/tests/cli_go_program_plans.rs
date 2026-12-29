use crate::common::{fixture, run, stdout};

fn plan(changed: &[&str], format: &str) -> String {
    plan_in(&fixture("go-program-tests"), changed, format)
}

fn plan_in(root: &std::path::Path, changed: &[&str], format: &str) -> String {
    let mut args = vec![
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    for file in changed {
        args.extend(["--changed-file", file]);
    }
    args.extend(["--format", format]);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    stdout(&output)
}

fn selected(changed: &str) -> Vec<String> {
    let paths = plan(&[changed], "paths");
    paths.lines().map(str::to_owned).collect()
}

fn fallback(changed: &[&str]) -> Option<String> {
    let report: serde_json::Value = serde_json::from_str(&plan(changed, "json")).unwrap();
    let reason = report["fallback_reason"].as_str().map(str::to_owned);
    assert_eq!(report["fallback_triggered"], reason.is_some());
    reason
}

#[test]
fn go_unit_test_does_not_take_the_end_to_end_test_out_of_the_plan() {
    for changed in [
        "program/cmd/server/greeting.go",
        "program/cmd/server/main.go",
    ] {
        assert_eq!(
            selected(changed),
            [
                "program/cmd/server/greeting_test.go",
                "program/e2e/run_test.go"
            ],
            "{changed}"
        );
    }
    assert_eq!(
        selected("untested/cmd/server/greeting.go"),
        ["untested/e2e/run_test.go"]
    );
    assert_eq!(
        fallback(&["program/cmd/server/greeting.go"]).unwrap(),
        "go source impact for `program/cmd/server/greeting.go` could not be determined, because \
         a test can start the program in `program/cmd/server` without importing it; falling back \
         to discovered go tests"
    );
}

#[test]
fn go_package_that_a_program_imports_keeps_the_end_to_end_test() {
    // `stock` reaches the program's own test, which says no more than its own would.
    for changed in [
        "imported/internal/price/price.go",
        "imported/internal/stock/stock.go",
    ] {
        assert_eq!(
            selected(changed),
            [
                "imported/cmd/server/main_test.go",
                "imported/e2e/run_test.go",
                "imported/internal/price/price_test.go"
            ],
            "{changed}"
        );
    }
}

#[test]
fn go_program_in_another_module_adds_the_tests_of_that_module() {
    assert_eq!(
        selected("words/words.go"),
        ["runner/e2e/run_test.go", "words/words_test.go"]
    );
}

#[test]
fn go_full_suite_fallback_asks_only_the_module_of_the_changed_file() {
    let root = fixture("go-program-tests");
    let selected = |changed, full_suite| -> Vec<String> {
        let output = run(&[
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--global-config-fallback",
            full_suite,
            "--format",
            "paths",
        ]);
        assert!(output.status.success(), "{output:?}");
        stdout(&output).lines().map(str::to_owned).collect()
    };
    // The program of `bare` uses `shared`, and `bare` has no test.
    for full_suite in ["false", "true"] {
        assert_eq!(
            selected("shared/shared.go", full_suite),
            ["shared/shared_test.go"],
            "{full_suite}"
        );
    }
    assert!(selected("bare/cmd/server/main.go", "false").is_empty());
    let every_test = selected("bare/cmd/server/main.go", "true");
    for test in ["library/cart/cart_test.go", "program/e2e/run_test.go"] {
        assert!(every_test.iter().any(|path| path == test), "{every_test:?}");
    }
}

#[test]
fn go_type_that_fits_an_interface_is_no_user_of_the_program() {
    assert_eq!(
        selected("contract/cmd/server/main.go"),
        ["contract/e2e/run_test.go", "contract/memory/memory_test.go"]
    );
}

#[test]
fn go_plan_stays_narrow_with_an_outside_test_or_without_a_program() {
    for (changed, expected) in [
        (
            "outside/cart/cart.go",
            vec!["outside/api/api_test.go", "outside/cart/cart_test.go"],
        ),
        // `service` imports `store`.
        (
            "layered/internal/store/store.go",
            vec!["layered/internal/service/service_test.go"],
        ),
        ("library/cart/cart.go", vec!["library/cart/cart_test.go"]),
        (
            "program/cmd/server/greeting_test.go",
            vec!["program/cmd/server/greeting_test.go"],
        ),
    ] {
        assert_eq!(selected(changed), expected, "{changed}");
        assert_eq!(fallback(&[changed]), None, "{changed}");
    }
}

#[test]
fn go_program_at_the_repository_root_is_named_by_a_dot() {
    let root = fixture("go-program-tests").join("rooted");
    assert_eq!(
        plan_in(&root, &["greeting.go"], "commands").trim(),
        "go test ./.\ngo test ./e2e"
    );
    let report = plan_in(&root, &["greeting.go"], "json");
    assert!(
        report.contains("start the program in `.` without"),
        "{report}"
    );
}

#[test]
fn go_fallback_reason_names_every_change_and_program_once() {
    assert_eq!(
        fallback(&[
            "rooted/greeting.go",
            "rooted/main.go",
            "imported/internal/price/price.go",
        ])
        .unwrap(),
        "go source impact for `imported/internal/price/price.go`, `rooted/greeting.go`, \
         `rooted/main.go` could not be determined, because a test can start the program in \
         `imported/cmd/server`, `rooted` without importing it; falling back to discovered go tests"
    );
}

#[test]
fn go_embed_selects_the_package_and_its_consumers() {
    let root = fixture("go-embed");
    for changed in ["store/queries/Get.sql", "store/one.sql"] {
        assert_eq!(
            plan_in(&root, &[changed], "paths")
                .lines()
                .collect::<Vec<_>>(),
            ["consumer/consumer_test.go", "store/store_test.go"],
            "{changed}"
        );
    }
    assert_eq!(
        plan_in(&root, &["store/wanted result.txt"], "paths").trim(),
        "store/store_test.go"
    );
}

#[test]
fn go_embed_resource_edges_follow_go_list() {
    let root = fixture("go-embed");
    // go list -json ./store reports these in EmbedFiles and TestEmbedFiles.
    let embedded = [
        ("store/store.go", vec!["store/queries/Get.sql"]),
        ("store/store_test.go", vec!["store/wanted result.txt"]),
        (
            "store/more.go",
            vec![
                "store/[config].json",
                "store/all/.dir/y",
                "store/all/_dir/x",
                "store/assets/inner/plain",
                "store/direct/.dot",
                "store/direct/_under",
                "store/escaped name.txt",
                "store/file name.txt",
                "store/letter2a.txt",
                "store/one.sql",
                "store/star3.txt",
                "store/stars/a/item",
            ],
        ),
        ("unrelated/unrelated_test.go", Vec::new()),
    ];
    for (file, expected) in embedded {
        let output = run(&[
            "dependencies",
            file,
            "--root",
            root.to_str().unwrap(),
            "--relationship",
            "resource",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let paths: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, expected, "{file}");
    }
}

#[test]
fn go_embed_program_uses_the_declaring_package_for_fallback() {
    // A test in the embedding library is inside its package, even though
    // the asset itself lives in a different directory.
    assert_eq!(
        selected("imported/internal/price/rates/default.txt"),
        selected("imported/internal/price/price.go")
    );
    let asset = "program/cmd/server/assets/greeting.txt";
    assert_eq!(
        selected(asset),
        [
            "program/cmd/server/greeting_test.go",
            "program/e2e/run_test.go"
        ]
    );
    let reason = fallback(&[asset]).unwrap();
    assert!(reason.contains(asset), "{reason}");
    assert!(
        reason.contains("start the program in `program/cmd/server`"),
        "{reason}"
    );
    let test_only = "program/cmd/server/assets/want.txt";
    assert_eq!(selected(test_only), ["program/cmd/server/greeting_test.go"]);
    assert_eq!(fallback(&[test_only]), None);
}

#[test]
fn go_embed_and_directory_read_follow_deleted_inputs() {
    for (name, deleted, expected) in [
        (
            "go-embed",
            "store/queries/Gone.sql",
            vec!["consumer/consumer_test.go", "store/store_test.go"],
        ),
        (
            "native-runtime-reads",
            "a/entries/gone.txt",
            vec!["a/other_test.go"],
        ),
    ] {
        let root = fixture(name);
        let diff = root.parent().unwrap().join("deleted-input.diff");
        let output = run(&[
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--diff",
            diff.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), expected.len(), "{report}");
        for (test, path) in selected.iter().zip(expected) {
            assert_eq!(test["test_file"], path);
            let reason = &test["reasons"][0];
            assert_eq!(reason["changed_file"], deleted);
            assert_eq!(reason["via"][0], "resource");
        }
    }
}
