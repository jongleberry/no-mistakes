use super::*;

fn helper_fixture_root() -> std::path::PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/dotnet-test-helpers/fixture"),
    )
}

#[test]
fn partial_test_helper_selects_owning_csproj_without_bare_target() {
    let root = helper_fixture_root();
    let changed = "dotnet-clients/tests/Core.Tests/GreeterTests.Helper.cs";

    let json_output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ]);
    assert!(
        json_output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&json_output)).unwrap();
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        vec![changed, "dotnet-clients/tests/Core.Tests/GreeterTests.cs"]
    );
    assert_eq!(plan["selected_tests"][0]["kind"], "support");
    assert!(plan["selected_tests"][1].get("kind").is_none());
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["config"],
        "dotnet-clients/tests/Core.Tests/Core.Tests.csproj"
    );
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["runner_args"],
        serde_json::json!([
            "dotnet-clients/tests/Core.Tests/Core.Tests.csproj",
            "--no-restore"
        ])
    );

    let commands_output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "commands",
    ]);
    assert!(commands_output.status.success());
    assert_eq!(
        stdout(&commands_output).trim(),
        "dotnet test dotnet-clients/tests/Core.Tests/Core.Tests.csproj --no-restore"
    );

    let checks_output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ]);
    assert!(
        checks_output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&checks_output.stderr)
    );
    let checks_report: serde_json::Value = serde_json::from_str(&stdout(&checks_output)).unwrap();
    let commands: Vec<_> = checks_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|check| check["command"].as_array())
        .collect();
    assert_eq!(
        commands,
        vec![&vec![
            serde_json::json!("dotnet"),
            serde_json::json!("test"),
            serde_json::json!("dotnet-clients/tests/Core.Tests/Core.Tests.csproj"),
            serde_json::json!("--no-restore"),
        ]]
    );
}

#[test]
fn static_helper_and_unreferenced_helper_never_emit_bare_dotnet_command() {
    let root = helper_fixture_root();

    let referenced = run(&[
        "tests",
        "plan", "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "dotnet-clients/tests/Core.Tests/ContractPaths.cs",
        "--format",
        "commands",
    ]);
    assert!(referenced.status.success());
    assert_eq!(
        stdout(&referenced).trim(),
        "dotnet test dotnet-clients/tests/Core.Tests/Core.Tests.csproj --no-restore"
    );

    for (name, filtered) in [
        ("UnusedHelper", false),
        ("IndexerHelper", false),
        ("CombinedTraitTests", true),
        ("QualifiedAttributeTests", true),
        ("SuffixedAttributeTests", true),
        ("NestedBracketAttrTests", true),
        ("TestAssembly", false),
    ] {
        let file = format!("dotnet-clients/tests/Core.Tests/{name}.cs");
        let filter = if filtered {
            format!(" --filter 'FullyQualifiedName~{name}'")
        } else {
            String::new()
        };
        let output = run(&[
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            &file,
            "--format",
            "commands",
        ]);
        assert!(output.status.success(), "{file}");
        assert_eq!(
            stdout(&output).trim(),
            format!("dotnet test dotnet-clients/tests/Core.Tests/Core.Tests.csproj --no-restore{filter}"),
            "{file}"
        );
    }
}

#[test]
fn method_attribute_aliases_keep_local_and_global_tests_eligible() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/native-support-methods");
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "checks/Aliased.cs",
        "--changed-file",
        "checks/Global.cs",
        "--changed-file",
        "checks/Helper.cs",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 3);
    for file in ["checks/Aliased.cs", "checks/Global.cs", "checks/Helper.cs"] {
        let test = selected
            .iter()
            .find(|item| item["test_file"] == file)
            .unwrap();
        if file == "checks/Helper.cs" {
            assert_eq!(test["kind"], "support");
        } else {
            assert!(test.get("kind").is_none(), "{test}");
        }
    }
}

#[test]
fn verbatim_attribute_components_keep_tests_eligible_and_discoverable() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/verbatim-attributes");
    let files = [
        "checks/Bare.cs",
        "checks/Other.cs",
        "checks/Member.cs",
        "checks/Prefix.cs",
        "checks/Qualified.cs",
        "checks/Local.cs",
        "checks/Shared.cs",
        "checks/Helper.cs",
        "checks/Plain.cs",
    ];
    let mut args = vec![
        "tests",
        "plan", "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    for path in files {
        args.extend(["--changed-file", path]);
    }
    let selected = |args: &[&str]| {
        let output = run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        plan["selected_tests"].as_array().unwrap().clone()
    };
    let included = selected(&args);
    assert_eq!(included.len(), files.len());
    for file in files {
        let entry = included
            .iter()
            .find(|item| item["test_file"] == file)
            .unwrap();
        if file == "checks/Helper.cs" {
            assert_eq!(entry["kind"], "support");
        } else {
            assert!(entry.get("kind").is_none(), "{entry}");
        }
    }

    // Implicit discovery also retains every compiled helper.
    args.extend(["--config", "discovery.yml"]);
    let discovered = selected(&args);
    for file in [
        "checks/Bare.cs",
        "checks/Member.cs",
        "checks/Prefix.cs",
        "checks/Qualified.cs",
    ] {
        assert!(
            discovered.iter().any(|item| item["test_file"] == file),
            "{file}: {discovered:?}"
        );
    }
}

#[test]
fn non_test_aliases_do_not_narrow_discovery_to_helpers() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/shadowed-attributes");
    let args = [
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "--changed-file",
    ];
    for (path, support) in [
        ("checks/Parser.cs", false),
        ("checks/Helper.cs", true),
        ("checks/Global.cs", true),
    ] {
        let mut request = args.to_vec();
        request.push(path);
        let output = run(&request);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = &plan["selected_tests"][0];
        assert_eq!(selected["test_file"], path, "{plan}");
        assert_eq!(selected["kind"].as_str(), support.then_some("support"));
    }
}

#[test]
fn linked_test_and_implicit_attribute_lookup_stay_eligible() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/linked-attributes");
    let output = run(&[
        "tests",
        "plan", "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "first/Shared.cs",
        "--changed-file",
        "first/Local.cs",
        "--changed-file",
        "last/Global.cs",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    for path in ["first/Shared.cs", "first/Local.cs", "last/Global.cs"] {
        let test = tests.iter().find(|test| test["test_file"] == path).unwrap();
        assert!(test.get("kind").is_none(), "{test}");
    }
}

#[test]
fn mixed_framework_discovery_and_project_edges_share_attribute_lookup() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/mixed-attributes");
    let expected = [
        "local/Alias.cs",
        "local/Both.cs",
        "local/LocalLookup.cs",
        "local/Sibling.cs",
        "shared/Escaped.cs",
        "shared/GlobalAlias.cs",
        "shared/GlobalLookup.cs",
        "shared/Qualified.cs",
    ];
    for changes in [&["library/Clock.cs"][..], &expected[..]] {
        let mut args = vec![
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ];
        for path in changes {
            args.extend(["--changed-file", path]);
        }
        let output = run(&args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), expected.len(), "{plan}");
        for path in expected {
            assert!(
                selected
                    .iter()
                    .any(|test| test["test_file"] == path && test.get("kind").is_none()),
                "{path}: {plan}"
            );
        }
    }
}

#[test]
fn transitive_project_impact_and_linked_test_membership_preserve_selection() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/project-membership");
    let plan = |paths: &[&str], fallback: &str| {
        let mut args = vec![
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
            "--global-config-fallback",
            fallback,
        ];
        for path in paths {
            args.extend(["--changed-file", *path]);
        }
        let output = run(&args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let owners = |report: &serde_json::Value| {
        let shared = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["test_file"] == "first/First.cs")
            .unwrap();
        shared["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|target| target["config"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for fallback in ["true", "false"] {
        let report = plan(&["core/Core.cs"], fallback);
        assert_eq!(owners(&report), ["last/Last.csproj"], "{report}");
        assert_eq!(report["fallback_triggered"], false);
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 3, "{report}");
        for path in ["unit/Unit.cs", "integration/Integration.cs"] {
            assert!(
                selected.iter().any(|entry| entry["test_file"] == path),
                "{report}"
            );
        }
    }
    for paths in [
        &["first/First.cs"][..],
        &["core/Core.cs", "first/First.cs"],
        &["core/Core.cs", "first/Assembly.cs"],
    ] {
        let report = plan(paths, "false");
        assert_eq!(
            owners(&report),
            ["first/First.csproj", "last/Last.csproj"],
            "{report}"
        );
    }
    let last = plan(&["core/Core.cs", "Last.sln"], "false");
    assert_eq!(owners(&last), ["last/Last.csproj"]);
    let both = plan(&["core/Core.cs", "First.sln"], "false");
    assert_eq!(owners(&both), ["first/First.csproj", "last/Last.csproj"]);
    let first = plan(&["First.sln"], "false");
    assert_eq!(owners(&first), ["first/First.csproj"]);
    let fallback = plan(&["core/Core.cs", "Unowned.cs"], "true");
    assert_eq!(fallback["fallback_triggered"], true);
    assert_eq!(
        owners(&fallback),
        ["first/First.csproj", "last/Last.csproj"]
    );
    let report = plan(&["first/Helper.cs"], "false");
    let selected = report["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{report}");
    assert_eq!(selected[0]["test_file"], "first/Helper.cs");
    assert_eq!(selected[0]["kind"], "support");

    let report = plan(&["first/ParentOnly.cs"], "false");
    let targets = report["selected_tests"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{report}");
    assert_eq!(targets[0]["config"], "Parent.csproj");
}

#[test]
fn solution_matches_project_aliases_without_rewriting_runner_arguments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/project-alias");
    let output = run(&[
        "tests",
        "plan", "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "Both.sln",
        "--global-config-fallback",
        "false",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let targets = report["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2, "{report}");
    assert_eq!(targets[1]["runner_args"][0], "last/./Last.csproj");
}
