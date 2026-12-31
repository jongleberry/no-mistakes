use crate::common::{fixture, run, stdout};

#[test]
fn go_context_filters_imports_and_expands_only_workspace_members() {
    let root = fixture("go-context");
    let config =
        no_mistakes::config::v2::load_v2_config(&root, Some(&root.join("default.yml"))).unwrap();
    assert_eq!(config.tests.go.modules, ["app"]);
    let path = root.to_str().unwrap();
    let output = run(&[
        "dependents",
        "app/ink/pen.go",
        "--root",
        path,
        "--format",
        "paths",
    ]);
    assert!(output.status.success());
    assert_eq!(
        stdout(&output).trim(),
        "app/ink/pen_test.go\napp/reader/active_linux_amd64.go"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("app/reader/malformed.go"));
    let output = run(&[
        "tests",
        "plan",
        "go",
        "--root",
        path,
        "--changed-file",
        "extra/size.go",
        "--format",
        "commands",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "go test ./extra");
    let default = run(&[
        "tests",
        "plan",
        "go",
        "--root",
        path,
        "--config",
        "default.yml",
        "--changed-file",
        "extra/size.go",
        "--format",
        "commands",
    ]);
    assert!(default.status.success());
    assert!(stdout(&default).trim().is_empty());
}

#[test]
fn go_explicit_tags_match_each_platform_suffix_independently() {
    let root = fixture("go-tags");
    let output = run(&[
        "dependents",
        "app/ink/pen.go",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "paths",
    ]);
    assert!(output.status.success());
    assert_eq!(
        stdout(&output).trim(),
        "app/quill/attached.go
app/quill/both_windows_arm64_test.go
app/quill/cutoff.go
app/quill/invalid_comment.go
app/quill/reed_windows.go
app/quill/stem_arm64.go"
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("quill"));
}

fn package_paths(command: &str, file: &str) -> Vec<String> {
    let root = fixture("go-package-tests");
    let root = root.to_str().unwrap();
    let output = run(&[command, file, "--root", root, "--format", "paths"]);
    assert!(output.status.success(), "{output:?}");
    stdout(&output).lines().map(str::to_owned).collect()
}

fn package_plan(changed: &str, extra: &[&str]) -> Vec<String> {
    let root = fixture("go-package-tests");
    let mut args = vec![
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    args.extend(["--changed-file", changed, "--format", "commands"]);
    args.extend(extra);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    stdout(&output).lines().map(str::to_owned).collect()
}

#[test]
fn go_unexported_names_connect_the_files_of_a_package() {
    assert_eq!(
        package_paths("dependents", "cart/discount.go"),
        [
            "api/api.go",
            "cart/cart.go",
            "cart/discount_test.go",
            "api/api_test.go"
        ]
    );
    assert_eq!(
        package_paths("dependents", "coupon/discount.go"),
        [
            "coupon/coupon.go",
            "coupon/coupon_test.go",
            "coupon/helpers_test.go"
        ]
    );
    assert_eq!(
        package_paths("dependents", "coupon/helpers_test.go"),
        ["coupon/coupon_test.go"]
    );
    assert_eq!(
        package_paths("dependents", "cmd/shop/settings.go"),
        ["cmd/shop/main.go", "cmd/shop/main_test.go"]
    );
}

#[test]
fn go_files_that_never_compile_together_are_not_connected() {
    // `clock.go` may be built with either platform file, and each platform file
    // only with its own `read`.
    for variant in ["clock/ticks_linux.go", "clock/ticks_windows.go"] {
        assert_eq!(
            package_paths("dependents", variant),
            ["clock/clock.go", "clock/clock_test.go"]
        );
        assert!(package_paths("dependencies", variant).is_empty());
    }
    // Two programs in one folder, each with its own `run`.
    for script in ["scripts/export.go", "scripts/restore.go"] {
        assert!(package_paths("dependents", script).is_empty(), "{script}");
    }
}

#[test]
fn go_test_correspondence_ignores_files_that_only_share_the_package() {
    let root = fixture("go-package-tests");
    let root = root.to_str().unwrap();
    let config = "correspondence.yml";
    let args = [
        "check", "--root", root, "--config", config, "--format", "json",
    ];
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(&args))).unwrap();
    let findings: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| (finding["file"].as_str().unwrap(), &finding["target"]))
        .collect();
    assert_eq!(
        findings,
        [
            // They run with their source and never use it.
            ("cmd/shop/main_test.go", &"cmd/shop/main.go".into()),
            ("coupon/coupon_test.go", &"coupon/coupon.go".into()),
            // No source has their name.
            ("coupon/helpers_test.go", &serde_json::Value::Null),
            ("price/export_test.go", &serde_json::Value::Null),
        ]
    );
}

#[test]
fn go_package_level_names_are_followed_in_every_syntax_form() {
    let root = fixture("go-package-tests");
    let mut expected: Vec<String> = std::fs::read_dir(root.join("forms"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("use_") || name == "names_test.go")
        .map(|name| format!("forms/{name}"))
        .collect();
    expected.sort();
    assert_eq!(package_paths("dependents", "forms/names.go"), expected);
}

#[test]
fn go_tests_depend_on_every_file_of_the_package_they_run_with() {
    assert_eq!(
        package_paths("dependencies", "cart/discount_test.go"),
        ["cart/cart.go", "cart/discount.go", "cart/totals.go"]
    );
    assert_eq!(
        package_paths("dependencies", "price/price_test.go"),
        ["price/export_test.go", "price/price.go", "price/round.go"]
    );
}

#[test]
fn go_plan_selects_the_tests_of_the_changed_package_and_its_importers() {
    for (changed, expected) in [
        ("cart/discount.go", vec!["go test ./api", "go test ./cart"]),
        ("cart/totals.go", vec!["go test ./api", "go test ./cart"]),
        // A test of any package can start the program.
        (
            "cmd/shop/settings.go",
            vec![
                "go test ./api",
                "go test ./cart",
                "go test ./clock",
                "go test ./cmd/shop",
                "go test ./coupon",
                "go test ./forms",
                "go test ./price",
            ],
        ),
        ("price/round.go", vec!["go test ./price"]),
        ("coupon/discount.go", vec!["go test ./coupon"]),
        ("forms/not_field.go", vec!["go test ./forms"]),
    ] {
        assert_eq!(package_plan(changed, &[]), expected, "{changed}");
    }
}

#[test]
fn go_package_links_respect_the_build_context_and_plan_scope() {
    let build = ["--config", "build.yml"];
    assert_eq!(
        package_plan("clock/ticks_linux.go", &build),
        ["go test ./clock"]
    );
    let scoped = ["--config", "scoped.yml", "--environment", "pre-push"];
    assert_eq!(package_plan("cart/discount.go", &scoped), ["go test ./api"]);
}

#[test]
fn go_exported_names_are_found_without_a_test_correspondence_rule() {
    // The line-based reader misses `ErrB` of a grouped `var` and `Max` of
    // `var Min, Max`, which `second.go` and `upper.go` use.
    let root = fixture("go-exported-names");
    let root = root.to_str().unwrap();
    let output = run(&[
        "dependents",
        "names/names.go",
        "--root",
        root,
        "--format",
        "paths",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout(&output).trim(),
        "names/first.go\nnames/second.go\nnames/upper.go"
    );
}

#[test]
fn go_build_context_excludes_inactive_sources_and_tests_from_plans() {
    let root = fixture("go-build-plan");
    let root = root.to_str().unwrap();
    let plan = |config: &str, changed: &str| -> serde_json::Value {
        let output = run(&[
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root,
            "--config",
            config,
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let selected = |report: &serde_json::Value| -> Vec<String> {
        report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap().to_owned())
            .collect()
    };

    for excluded in ["pkg/platform/arch_windows.go", "pkg/platform/wasm_only.go"] {
        let report = plan(".no-mistakes.yml", excluded);
        assert_eq!(
            selected(&report),
            Vec::<String>::new(),
            "{excluded}: {report}"
        );
        assert_eq!(report["fallback_triggered"], false, "{excluded}: {report}");
    }

    let malformed = plan(".no-mistakes.yml", "pkg/platform/malformed.go");
    assert_eq!(malformed["fallback_triggered"], true, "{malformed}");

    let tagged_off = plan(".no-mistakes.yml", "pkg/store/integration_test.go");
    assert_eq!(selected(&tagged_off), Vec::<String>::new(), "{tagged_off}");
    assert_eq!(tagged_off["fallback_triggered"], false, "{tagged_off}");

    let checks = run(&[
        "impacted-checks",
        "pkg/store/integration_test.go",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert!(checks.status.success(), "{checks:?}");
    let checks_json: serde_json::Value = serde_json::from_str(&stdout(&checks)).unwrap();
    assert_eq!(
        checks_json["checks"],
        serde_json::json!([]),
        "{checks_json}"
    );

    let testdata = plan(".no-mistakes.yml", "pkg/store/testdata/seed.sql");
    assert_eq!(
        selected(&testdata),
        vec!["pkg/store/store_test.go"],
        "{testdata}"
    );

    let tagged_on = plan("integration.yml", "pkg/store/integration_test.go");
    assert_eq!(
        selected(&tagged_on),
        vec!["pkg/store/integration_test.go"],
        "{tagged_on}"
    );

    let pkg_root = fixture("go-package-tests");
    let pkg_out = run(&[
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        pkg_root.to_str().unwrap(),
        "--config",
        "build.yml",
        "--changed-file",
        "clock/ticks_windows.go",
        "--format",
        "json",
    ]);
    assert!(pkg_out.status.success(), "{pkg_out:?}");
    let pkg_json: serde_json::Value = serde_json::from_str(&stdout(&pkg_out)).unwrap();
    assert_eq!(selected(&pkg_json), Vec::<String>::new(), "{pkg_json}");
    assert_eq!(pkg_json["fallback_triggered"], false, "{pkg_json}");
}

#[test]
fn go_build_context_keeps_fallback_when_base_file_was_included() {
    let base_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/go-build-plan/transition");
    let overlays = base_dir.join("overlays");
    let git_run = |cwd: &std::path::Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(cwd)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("git should run");
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    let setup = || {
        let dir = crate::saved_fixture::materialize_path(&base_dir.join("base"));
        git_run(dir.path(), &["init"]);
        git_run(dir.path(), &["add", "."]);
        git_run(dir.path(), &["commit", "-m", "base"]);
        dir
    };
    let run_plan = |root: &std::path::Path, base_ref: &str, changed: &str| -> serde_json::Value {
        let out = run(&[
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--base",
            base_ref,
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert!(out.status.success(), "{out:?}");
        serde_json::from_str(&stdout(&out)).unwrap()
    };
    let selected = |report: &serde_json::Value| -> Vec<String> {
        report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap().to_owned())
            .collect()
    };

    let src_excluded = setup();
    std::fs::copy(
        overlays.join("core_excluded.go"),
        src_excluded.path().join("pkg/core/core.go"),
    )
    .unwrap();
    let report = run_plan(src_excluded.path(), "HEAD", "pkg/core/core.go");
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected(&report),
        vec!["pkg/core/core_test.go", "pkg/core/helper_test.go"],
        "{report}"
    );

    let missing_ref = run_plan(src_excluded.path(), "nonexistent-ref", "pkg/core/core.go");
    assert_eq!(missing_ref["fallback_triggered"], true, "{missing_ref}");

    let helper_excluded = setup();
    std::fs::copy(
        overlays.join("helper_excluded_test.go"),
        helper_excluded.path().join("pkg/core/helper_test.go"),
    )
    .unwrap();
    let report = run_plan(helper_excluded.path(), "HEAD", "pkg/core/helper_test.go");
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(selected(&report), vec!["pkg/core/core_test.go"], "{report}");

    let wasm_edited = setup();
    std::fs::copy(
        overlays.join("wasm_edited.go"),
        wasm_edited.path().join("pkg/wasm/main.go"),
    )
    .unwrap();
    let report = run_plan(wasm_edited.path(), "HEAD", "pkg/wasm/main.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected(&report), Vec::<String>::new(), "{report}");

    let wasm_added = setup();
    std::fs::copy(
        overlays.join("new_wasm.go"),
        wasm_added.path().join("pkg/wasm/extra.go"),
    )
    .unwrap();
    let report = run_plan(wasm_added.path(), "HEAD", "pkg/wasm/extra.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected(&report), Vec::<String>::new(), "{report}");
}
