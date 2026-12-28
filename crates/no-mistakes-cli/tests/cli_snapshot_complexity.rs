use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn complexity_json_matches_snapshot() {
    let total = rules_path("complexity", "fixture", "file-total");
    let mixed = rules_path("complexity", "fixture", "mixed");
    let baseline = rules_path("complexity", "fixture", "baseline");
    let unanalyzable = rules_path("complexity", "fixture", "unanalyzable");
    let native = rules_path("complexity", "fixture", "native");
    let result = assert_saved_fixture_report(
        "complexity",
        &[
            ("native", native.clone(), native.join(".no-mistakes.yml")),
            ("file-total", total.clone(), total.join(".no-mistakes.yml")),
            (
                "duplicate-file-total",
                total.clone(),
                total.join("duplicate.yml"),
            ),
            ("mixed", mixed.clone(), mixed.join(".no-mistakes.yml")),
            ("default-off", mixed.clone(), mixed.join("default-off.yml")),
            (
                "optional-chaining-off",
                mixed.clone(),
                mixed.join("optional-chaining-off.yml"),
            ),
            (
                "optional-chaining-on",
                mixed.clone(),
                mixed.join("optional-chaining-on.yml"),
            ),
            (
                "baseline",
                baseline.clone(),
                baseline.join(".no-mistakes.yml"),
            ),
            (
                "baseline-custom-message",
                baseline.clone(),
                baseline.join("custom-message.yml"),
            ),
            (
                "invalid-baseline",
                baseline.clone(),
                baseline.join("invalid-baseline.yml"),
            ),
            (
                "unanalyzable-report",
                unanalyzable.clone(),
                unanalyzable.join("report.yml"),
            ),
            (
                "unanalyzable-advise",
                unanalyzable.clone(),
                unanalyzable.join("advise.yml"),
            ),
            (
                "unanalyzable-ignore",
                unanalyzable.clone(),
                unanalyzable.join("ignore.yml"),
            ),
        ],
        &[],
        &[],
    );
    let custom_rules = result["baseline-custom-message"]["report"]["rules"]
        .as_array()
        .unwrap();
    let stale: Vec<_> = custom_rules
        .iter()
        .filter(|finding| finding["target"] == "stale-baseline")
        .collect();
    assert_eq!(stale.len(), 2, "{custom_rules:#?}");
    assert!(stale.iter().all(|finding| {
        finding["file"] == "complexity-baseline.json"
            && finding["message"]
                .as_str()
                .unwrap()
                .starts_with("Keep complexity baselines current. stale baseline entry for ")
    }));
    assert_ne!(stale[0]["message"], stale[1]["message"]);
}

#[test]
fn complexity_invalid_options_fail_early_with_exit_2() {
    let root = rules_path("complexity", "fixture", "errors");
    for (config, expected) in [
        ("unknown-option.yml", "bogusOption"),
        ("null-file-max.yml", "fileMax"),
        ("null-folder-file-max.yml", "fileMax"),
        ("zero-max.yml", "options.max"),
        ("empty-threshold-paths.yml", "options.thresholds[0]"),
        (
            "crap-missing-limit.yml",
            "requires max in options.thresholds[0]",
        ),
        (
            "complexity-missing-limit.yml",
            "requires max or fileMax in options.thresholds[0]",
        ),
        ("escaping-baseline.yml", "options.baselineFile"),
        ("duplicate-exception.yml", "duplicate entry"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "--jobs", "1", "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{config}: {stderr}");
        assert!(output.stdout.is_empty(), "{config}: {stderr}");
        assert!(stderr.contains(expected), "{config}: {stderr}");
    }
}

#[test]
fn complexity_check_with_files_matches_mixed_fixture() {
    let root = rules_path("complexity", "fixture", "mixed");
    let config: no_mistakes::config::v2::NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = vec![root.join("src/app.ts"), root.join("src/service.rs")];
    let findings =
        no_mistakes::codebase::rules::complexity::check_with_files(&root, &config, &files).unwrap();
    let summary: Vec<(&str, Option<&str>, usize)> = findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref(), f.line))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("src/app.ts", Some("branchy"), 5),
            ("src/service.rs", Some("check_access"), 1),
        ]
    );
    assert!(findings[0].message.contains("cyclomatic complexity 5"));
    assert!(findings[1].message.contains("cyclomatic complexity 4"));
}

#[test]
fn complexity_rust_macro_review_matches_snapshot() {
    let root = rules_path("complexity", "fixture", "rust-review");
    let same_line = rules_path("complexity", "fixture", "rust-same-line-macros");
    let result = super::check_json_snapshot::assert_saved_fixture_report(
        "complexity_rust_macro_review",
        &[
            ("report", root.clone(), root.join(".no-mistakes.yml")),
            (
                "same-line-custom-message",
                same_line.clone(),
                same_line.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    let report = &result["report"]["report"];
    assert!(report["rules"].as_array().unwrap().iter().any(|finding| {
        finding["file"] == "src/opaque.rs" && finding["target"] == "understood"
    }));
    assert!(report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| { finding["file"] == "src/annotated.rs" && finding["line"] == 10 }));
    assert!(report["rules"].as_array().unwrap().iter().any(|finding| {
        finding["file"] == "src/opaque.rs"
            && finding["target"] == "unanalyzable"
            && finding["line"] == 15
    }));
    assert!(report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["file"] == "src/opaque.rs" && finding["line"] == 2));
    assert!(report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| { finding["file"] == "src/annotated.rs" && finding["line"] == 4 }));
    let same_line_rules = result["same-line-custom-message"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(same_line_rules.len(), 2, "{same_line_rules:#?}");
    assert!(same_line_rules.iter().all(|finding| {
        finding["file"] == "src/two_macros.rs"
            && finding["line"] == 2
            && finding["target"] == "unanalyzable"
            && finding["message"]
                .as_str()
                .unwrap()
                .starts_with("Review opaque Rust macros. cannot verify ")
    }));
    assert_ne!(same_line_rules[0]["message"], same_line_rules[1]["message"]);
}

#[test]
fn complexity_rust_json_select_matches_snapshot() {
    let root = rules_path("complexity", "fixture", "rust-json-select");
    let result = assert_saved_fixture_report(
        "complexity_rust_json_select",
        &[("report", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = result["report"]["report"]["rules"].as_array().unwrap();
    let scores: Vec<(&str, &str)> = rules
        .iter()
        .filter(|finding| finding["target"] != "unanalyzable")
        .map(|finding| {
            (
                finding["target"].as_str().unwrap(),
                finding["message"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(scores.len(), 4, "{rules:#?}");
    for (target, score) in [("render", "complexity 2"), ("nested", "complexity 6")] {
        assert!(scores
            .iter()
            .any(|(name, message)| *name == target && message.contains(score)));
    }
    let opaque: Vec<_> = rules
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(opaque.len(), 3, "{opaque:#?}");
    assert!(opaque
        .iter()
        .all(|finding| finding["file"] == "src/opaque.rs"));
}

#[test]
fn complexity_programmatic_report_preserves_partial_rust_scores() {
    use no_mistakes::codebase::rules::complexity::{analyze_complexity, ComplexityApiOptions};
    let root = rules_path("complexity", "fixture", "rust-review");
    let report = analyze_complexity(&ComplexityApiOptions {
        root: Some(root),
        files: vec!["src/opaque.rs".into()],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(report.files_analyzed, 0);
    assert_eq!(report.functions.len(), 1);
    assert_eq!(report.functions[0].name, "understood");
    assert_eq!(report.unanalyzable.len(), 2);
    assert!(report
        .unanalyzable
        .iter()
        .all(|finding| finding.file == "src/opaque.rs"));
}

#[test]
fn complexity_rust_macro_scoping_matches_snapshot() {
    let root = rules_path("complexity", "fixture", "rust-macro-scoping");
    let result = assert_saved_fixture_report(
        "complexity_rust_macro_scoping",
        &[("report", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = result["report"]["report"]["rules"].as_array().unwrap();
    let by_file = |file: &str, unanalyzable: bool| {
        rules
            .iter()
            .filter(|finding| finding["file"] == file)
            .filter(|finding| (finding["target"] == "unanalyzable") == unanalyzable)
            .count()
    };
    // Scored: imported::scored, nested::block_import, local_import.
    assert_eq!(by_file("src/modules.rs", false), 3, "{rules:#?}");
    // Opaque: sibling, nested::child, conflicting, local_shadow, rebound.
    assert_eq!(by_file("src/modules.rs", true), 5, "{rules:#?}");
    // Scored: qualified. Opaque: shadowed, macro_use shadow.
    assert_eq!(by_file("src/shadow.rs", false), 1, "{rules:#?}");
    assert_eq!(by_file("src/shadow.rs", true), 2, "{rules:#?}");
    // Scored: trailing_call, trailing_try, else_last. Opaque: else_first, else_twice.
    assert_eq!(by_file("src/select.rs", false), 3, "{rules:#?}");
    assert_eq!(by_file("src/select.rs", true), 2, "{rules:#?}");
    // Declaration order: calls before a `macro_rules!` stay scored; later calls are opaque.
    assert_eq!(by_file("src/order.rs", false), 2, "{rules:#?}");
    assert_eq!(by_file("src/order.rs", true), 2, "{rules:#?}");
    // `#[macro_use] mod name;` files shadow only after the module, and only their names.
    assert_eq!(by_file("src/file_modules.rs", false), 3, "{rules:#?}");
    assert_eq!(by_file("src/file_modules.rs", true), 1, "{rules:#?}");
    // An unreadable module is unanalyzable; a nested macro_use file is followed.
    assert_eq!(
        by_file("src/file_modules_missing.rs", false),
        1,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_missing.rs", true),
        1,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_nested.rs", false),
        1,
        "{rules:#?}"
    );
    assert_eq!(by_file("src/file_modules_nested.rs", true), 1, "{rules:#?}");
    assert_eq!(by_file("src/file_modules_path.rs", false), 0, "{rules:#?}");
    assert_eq!(by_file("src/file_modules_path.rs", true), 1, "{rules:#?}");
    // A conditional path or a macro call in a loaded module could change which
    // `macro_rules!` shadow the import, so neither is scored as the known macro.
    assert_eq!(
        by_file("src/file_modules_cfg_attr.rs", false),
        0,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_cfg_attr.rs", true),
        1,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_generated.rs", false),
        0,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_generated.rs", true),
        1,
        "{rules:#?}"
    );
    // A bare `#[macro_use]` module leaks only the macros its file defines; a
    // `cfg_attr` that does not mention `macro_use` leaks nothing.
    assert_eq!(
        by_file("src/file_modules_cfg_attr_macro_use.rs", false),
        1,
        "{rules:#?}"
    );
    // A `cfg_attr(..., macro_use)` module may leak any macro: unknown.
    assert_eq!(
        by_file("src/file_modules_cfg_attr_macro_use.rs", true),
        1,
        "{rules:#?}"
    );
    // A private `use` is invisible to the parent; `pub(super)` and ancestor
    // private `use` stay opaque.
    assert_eq!(by_file("src/private_use.rs", false), 1, "{rules:#?}");
    // `::core` and a `cfg`-duplicated parent do not prove the target module.
    assert_eq!(by_file("src/private_use.rs", true), 4, "{rules:#?}");
    // A function import never shadows the macro; unseen or macro-named targets stay opaque.
    assert_eq!(by_file("src/namespaces.rs", false), 3, "{rules:#?}");
    assert_eq!(by_file("src/namespaces.rs", true), 7, "{rules:#?}");
    assert_eq!(
        by_file("src/file_modules_inline_path.rs", false),
        1,
        "{rules:#?}"
    );
    assert_eq!(
        by_file("src/file_modules_inline_path.rs", true),
        1,
        "{rules:#?}"
    );
}

#[test]
fn rust_span_storage_score_matches_snapshot() {
    let root = rules_path("complexity", "fixture", "rust-span-storage");
    assert_saved_fixture_report(
        "complexity_rust_span_storage",
        &[("rust", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn complexity_language_support_matches_snapshot() {
    let root = rules_path("complexity", "fixture", "language-support");
    assert_saved_fixture_report(
        "complexity_language_support",
        &[(
            "equivalent-branches",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
}

#[test]
fn go_python_complexity_ambiguous_coverage() {
    let root = rules_path("complexity", "fixture", "go-coverage");
    let result = assert_saved_fixture_report(
        "go_python_coverage_paths",
        &[
            ("coverage", root.clone(), root.join(".no-mistakes.yml")),
            ("file", root.clone(), root.join("file.yml")),
        ],
        &[],
        &[],
    );
    let scoped = result["file"]["report"]["rules"].as_array().unwrap();
    assert_eq!(scoped.len(), 2);
    assert_eq!(scoped[0]["file"], "one/score.go");
    assert!(scoped[0]["message"].as_str().unwrap().contains("no usable"));
    assert_eq!(scoped[1]["file"], "tab/score.go");
    assert!(scoped[1]["message"]
        .as_str()
        .unwrap()
        .contains("0.0% line coverage"));
    let rows = result["coverage"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    for file in ["one/score.go", "two/score.go", "loose.go"] {
        assert!(rows.iter().any(
            |row| row["file"] == file && row["message"].as_str().unwrap().contains("no usable")
        ));
    }
    for file in ["choice.py", "tab/score.go"] {
        assert!(rows.iter().any(|row| row["file"] == file
            && row["message"]
                .as_str()
                .unwrap()
                .contains("0.0% line coverage")));
    }
}

#[test]
fn go_python_complexity_and_coverage() {
    let root = rules_path("complexity", "fixture", "go-python");
    let result = assert_saved_fixture_report(
        "go_python_metrics",
        &[
            ("lcov", root.clone(), root.join(".no-mistakes.yml")),
            ("native", root.clone(), root.join("native.yml")),
        ],
        &[],
        &[],
    );
    let lcov = result["lcov"]["report"]["rules"].as_array().unwrap();
    assert_eq!(lcov.len(), 4);
    let native = result["native"]["report"]["rules"].as_array().unwrap();
    assert!(!native
        .iter()
        .any(|f| f["file"].as_str().unwrap().starts_with("generated")));
    for name in ["Worker::Run", "Worker::run", "route", "Charge"] {
        assert!(
            native.iter().any(|f| f["target"] == name
                && f["rule"] == "crap"
                && f["message"]
                    .as_str()
                    .unwrap()
                    .contains("50.0% line coverage")),
            "{name}: {native:?}"
        );
    }
    assert!(!native
        .iter()
        .any(|f| f["target"] == "Worker::Run" && f["rule"] == "complexity"));
}

#[path = "cli_snapshot_complexity/tree_metrics.rs"]
mod tree_metrics;

#[path = "cli_snapshot_complexity_jvm.rs"]
mod cli_snapshot_complexity_jvm;

#[test]
fn go_profile_checks_outer_module_before_crediting_nested_file() {
    let services = rules_path("complexity", "fixture", "go-outer/services");
    let workspace = rules_path("complexity", "fixture", "go-work");
    let config = ".no-mistakes.yml";
    let result = assert_saved_fixture_report(
        "go_profile_outer_module",
        &[
            ("collision", services.clone(), services.join(config)),
            ("workspace", workspace.clone(), workspace.join(config)),
        ],
        &[],
        &[],
    );
    let collision = result["collision"]["report"]["rules"].as_array().unwrap();
    assert_eq!(collision.len(), 1);
    assert_eq!(collision[0]["file"], "nested/score.go");
    assert_eq!(collision[0]["target"], "Score");
    assert!(collision[0]["message"]
        .as_str()
        .unwrap()
        .contains("no usable"));

    let control = result["workspace"]["report"]["rules"].as_array().unwrap();
    assert_eq!(control.len(), 1);
    assert_eq!(control[0]["file"], "nested/util.go");
    assert!(control[0]["message"]
        .as_str()
        .unwrap()
        .contains("0.0% line coverage"));
}
