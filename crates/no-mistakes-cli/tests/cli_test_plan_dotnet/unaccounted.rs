use super::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn render(extra: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/unaccounted");
    let mut args = vec![
        "tests",
        "plan",
        "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/Clock.cs",
        "--changed-file",
        "src/Page.xaml",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output)
}

fn plan(extra: &[&str]) -> Value {
    let mut args = vec!["--format", "json"];
    args.extend_from_slice(extra);
    serde_json::from_str(&render(&args)).unwrap()
}

#[test]
fn asset_gap_is_visible_without_widening() {
    let report = plan(&["--include-comment"]);
    assert_eq!(
        report["unaccounted_changed_files"],
        json!(["src/Page.xaml"])
    );
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(report["selected_tests"].as_array().unwrap().len(), 1);
    assert!(report["comment"]
        .as_str()
        .unwrap()
        .contains("⚠️ No selected test"));
    assert_eq!(render(&["--format", "paths"]).trim(), "tests/ClockTests.cs");
    insta::assert_snapshot!(render(&["--format", "explain"]));
}

#[test]
fn mapped_asset_has_a_real_reason() {
    let report = plan(&["--config", "mapped.yml"]);
    assert!(report.get("unaccounted_changed_files").is_none());
    let reason = &report["selected_tests"][1]["reasons"][0];
    assert_eq!(reason["changed_file"], "src/Page.xaml");
    assert_eq!(reason["via"][0], "configured-trigger");
}

#[test]
fn optional_fallback_preserves_evidence_and_respects_scope() {
    let report = plan(&["--environment", "ci"]);
    assert_eq!(
        report["unaccounted_changed_files"],
        json!(["src/Page.xaml"])
    );
    assert_eq!(report["fallback_triggered"], true);
    assert!(report["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("src/Page.xaml"));
    assert_eq!(
        report["selected_tests"][0]["reasons"][0]["changed_file"],
        "src/Clock.cs"
    );
    assert_eq!(
        report["groups"][1]["selected"],
        json!(["views/PageTests.cs"])
    );
    assert_eq!(report["execution_targets"].as_array().unwrap().len(), 2);
    let scoped = plan(&["--environment", "ci", "--include-glob", "views/**"]);
    assert_eq!(scoped["unaccounted_changed_files"], scoped["changed_files"]);
    assert_eq!(scoped["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(
        scoped["selected_tests"][0]["test_file"],
        "views/PageTests.cs"
    );
}

#[test]
fn copied_data_selects_only_the_copying_project_and_warns_once_per_input() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-copied-data");
    for changed in [
        "suite/data/runtime/changed.json",
        "suite/data/static.json",
        "suite/data/tea.json",
        "suite/data/price.txt",
        "coffee.json",
        "suite/data/glob/nested/oolong.json",
        "linked/nested/chai.json",
        "linked/excluded/nested/mint.json",
        "suite/data/unused.json",
    ] {
        let output = run(&[
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--full-suite-threshold=off",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = report["selected_tests"].as_array().unwrap();
        let warnings: Vec<_> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|warning| warning["type"] == "unaccounted-change")
            .collect();
        assert_eq!(report["fallback_triggered"], false);
        if changed == "suite/data/unused.json" || changed == "linked/excluded/nested/mint.json" {
            assert!(selected.is_empty() && warnings.is_empty(), "{report}");
            continue;
        }
        assert_eq!(selected.len(), 2, "{report}");
        assert_eq!(selected[0]["test_file"], "suite/MenuTests.cs");
        assert_eq!(selected[1]["test_file"], "suite/PriceTests.cs");
        assert_eq!(warnings.len(), 1, "{report}");
        assert_eq!(warnings[0]["file"], changed);
        assert!(warnings[0]["message"].as_str().unwrap().contains(changed));
    }
}

#[test]
fn deleted_copied_data_selects_only_the_matching_project() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-copied-data");
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("deleted.diff").to_str().unwrap(),
        "--full-suite-threshold=off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let selected: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        ["suite/MenuTests.cs", "suite/PriceTests.cs"],
        "{report}"
    );
    let mut copied: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "unaccounted-change")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    copied.sort_unstable();
    assert_eq!(
        copied,
        [
            "retired/nested/last.json",
            "retired/restored.json",
            "suite/data/glob/deleted.json",
            "suite/data/runtime/deleted.json"
        ]
    );
    assert_eq!(
        report["unaccounted_changed_files"],
        json!([
            "retired/deleted.json",
            "retired/excluded/skip.json",
            "retired/updated.json"
        ])
    );
}

fn auto_data_plan(changed: &str, extra: &[&str]) -> Value {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-auto-data");
    let mut args = vec![
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn auto_data_matches_configured_suite_recommendation() {
    let changed = "Menu.Tests/large.json";
    let auto = auto_data_plan(changed, &[]);
    let configured = auto_data_plan(changed, &["--config", "explicit.yml"]);
    assert_eq!(auto["fallback_triggered"], true, "{auto}");
    assert_eq!(auto["fallback_reason"], configured["fallback_reason"]);
    assert_eq!(auto["warnings"][0]["type"], "unaccounted-change");
    assert_eq!(auto["warnings"][0]["file"], changed);
    assert_eq!(auto["warnings"][0], configured["warnings"][0]);
}

#[test]
fn auto_data_respects_output_items_and_project_boundaries() {
    for (changed, copied) in [
        ("Menu.Tests/large.json", true),
        ("Menu.Tests/tea.json", true),
        ("linked.json", true),
        ("Menu.Tests/data/nested/tea.json", true),
        ("shared/coffee.json", true),
        ("shared/excluded/mint.json", false),
        ("Menu.Tests/unused.json", false),
        ("Menu.Tests/copies/skip.json", false),
        ("Menu.Tests/copies/back.json", true),
        ("Menu.Tests/copies/other.json", true),
        ("Menu.Tests/copies/conditional.json", true),
        ("Menu.Tests/copies/keep.json", true),
        ("Menu.Tests/data/nested/removed1.json", false),
    ] {
        let report = auto_data_plan(changed, &["--full-suite-threshold=off"]);
        let selected: Vec<_> = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        let warnings = report["warnings"].as_array().unwrap();
        if copied {
            assert_eq!(
                selected,
                ["Menu.Tests/MenuTests.cs", "Menu.Tests/PriceTests.cs"],
                "{report}"
            );
            assert_eq!(warnings.len(), 1, "{report}");
            assert_eq!(warnings[0]["file"], changed);
            assert_eq!(warnings[0]["type"], "unaccounted-change");
        } else {
            assert!(selected.is_empty() && warnings.is_empty(), "{report}");
        }
    }
}

#[test]
fn auto_data_preserves_untraceable_central_package_and_fallback_tests() {
    let fixture = super::saved_fixture::materialize("test-plan", "dotnet-auto-mixed");
    let root = fixture.path();
    super::git_init(root);
    let props = "Directory.Packages.props";
    let data = "Menu.Tests/large.json";
    super::replace_from_change(root, "bump.props", props);
    let baseline = super::semantic_plan(root, props, true);
    super::replace_from_change(root, "large.json", data);
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--base",
        "HEAD",
        "--changed-file",
        props,
        "--changed-file",
        data,
        "--global-config-fallback",
        "true",
        "--full-suite-threshold=off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let mixed: Value = serde_json::from_str(&stdout(&output)).unwrap();
    for report in [&baseline, &mixed] {
        let selected: std::collections::BTreeSet<_> = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(
            selected,
            ["Menu.Tests/MenuTests.cs", "Other.Tests/OtherTests.cs"].into(),
            "{report}"
        );
        assert_eq!(report["fallback_triggered"], true, "{report}");
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| warning["type"] == "dotnet-dependency-untraceable"
                    && warning["file"] == props),
            "{report}"
        );
    }
    assert!(
        mixed["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["type"] == "unaccounted-change" && warning["file"] == data),
        "{mixed}"
    );
}

#[test]
fn incomplete_discovered_copy_owner_warns() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-incomplete");
    let plan = |options: &[&str]| {
        let mut args = vec![
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "Menu.Tests/large.json",
            "--full-suite-threshold=off",
        ];
        args.extend_from_slice(options);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        stdout(&output)
    };
    let skipped = |i| {
        format!(
        "Skipped MSBuild import `$(ExternalRoot)/Part{i}.props` because its MSBuild path expression could not be resolved statically"
    )
    };
    let details = |count| (1..=count).map(skipped).collect::<Vec<_>>().join("; ");
    let preview = format!(
        "Incomplete project analysis. {} and 1 more (see all 6 with `no-mistakes tests plan dotnet --format explain` using the same inputs)",
        details(5)
    );
    let full = format!("Incomplete project analysis. {}", details(6));
    for (options, expected) in [
        (&["--format", "json"][..], &preview),
        (&["--format", "json", "--full-warning-files"][..], &full),
    ] {
        let report: Value = serde_json::from_str(&plan(options)).unwrap();
        assert_eq!(
            report["selected_tests"][0]["test_file"],
            "Menu.Tests/MenuTests.cs"
        );
        let warnings = report["warnings"].as_array().unwrap();
        assert!(warnings
            .iter()
            .any(|w| w["type"] == "unaccounted-change" && w["file"] == "Menu.Tests/large.json"));
        let warning = warnings
            .iter()
            .find(|w| w["type"] == "dotnet-incomplete-project")
            .unwrap();
        assert_eq!(warning["file"], "Menu.Tests/Menu.Tests.csproj");
        assert_eq!(warning["message"], expected.as_str());
    }
    assert!(plan(&["--format", "explain"]).contains(&full));
}

#[test]
fn sdk_default_resources_follow_project_references_and_item_exclusions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-default-resources");
    let included = [
        "Labels/Strings.resx",
        "Labels/Strings.fr.resx",
        "Checks/Notice.resx",
        "Labels/Captions.resx",
        "Labels/Nested/Child.resx",
        "Labels/Deleted.resx",
    ];
    let excluded = [
        "Labels/loose.txt",
        "Labels/README.md",
        "Labels/Hidden.resx",
        "Labels/Retired.resx",
        "Labels/RetiredDeleted.resx",
        "Labels/Skip/Ignored.resx",
        "Labels/Local/Deleted.resx",
        "Labels/bin/Generated.resx",
        "Labels/obj/Generated.resx",
        "Other/Unused.resx",
        "Disabled/Unused.resx",
        "Legacy/Unused.resx",
    ];
    // Check each owner in isolation without launching MSBuild repeatedly.
    let cases = [(false, included.as_slice()), (true, &[][..])]
        .into_iter()
        .chain(included.chunks(1).map(|one| (true, one)));
    for (static_only, expected) in cases {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        if static_only {
            command.env("PATH", &root);
        }
        command
            .args([
                "tests",
                "plan",
                "dotnet",
                "--full-suite-threshold=off",
                "--root",
            ])
            .arg(&root)
            .args(["--format", "json"]);
        for path in expected.iter().copied().chain(excluded) {
            command.args(["--changed-file", path]);
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = report["selected_tests"].as_array().unwrap();
        if expected.is_empty() {
            assert!(selected.is_empty(), "{report}");
        } else {
            assert_eq!(selected.len(), 1, "{report}");
            assert_eq!(selected[0]["test_file"], "Checks/GreetingTests.cs");
        }
        let warnings: std::collections::BTreeSet<_> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["type"] == "unaccounted-change")
            .map(|w| w["file"].as_str().unwrap())
            .collect();
        assert_eq!(warnings, expected.iter().copied().collect(), "{report}");
    }
}

#[test]
fn sdk_default_resources_with_explicit_sdk_imports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-default-resources");
    let file = "Labels/Nested/OnlyChild.resx";
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        file,
        "--full-suite-threshold=off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    // The parent removes this file. Only the nested project owns it,
    // and the test project references only the parent.
    assert_eq!(report["selected_tests"], json!([]), "{report}");
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["type"] == "unaccounted-change" && warning["file"] == file),
        "{report}"
    );
}
