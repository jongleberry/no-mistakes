use super::*;
use std::collections::BTreeSet;

fn selected(file: &str) -> BTreeSet<String> {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    plan_files(fixture.path(), file)
}

fn plan_files(root: &Path, file: &str) -> BTreeSet<String> {
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        file,
        "--full-suite-threshold=off",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn private_types_stay_local_but_partial_parts_share_members() {
    assert_eq!(
        selected("Specs/Hidden.cs"),
        ["Specs/Hidden.cs".to_owned()].into()
    );
    assert!(selected("Specs/First.cs").contains("Specs/Second.cs"));
    assert!(selected("Specs/Second.cs").contains("Specs/First.cs"));
}

#[test]
fn only_the_namespace_declaration_name_is_masked() {
    let tests = selected("Specs/App.cs");
    assert!(!tests.contains("Specs/Header.cs"));
    assert!(!tests.contains("Specs/Block.cs"));
    assert!(tests.contains("Specs/Qualified.cs"));
    assert!(tests.contains("Specs/Alias.cs"));
}

#[test]
fn a_linked_source_cannot_bridge_unrelated_compilations() {
    let tests = selected("Specs/Hook.cs");
    assert!(tests.contains("Specs/Local.cs"));
    assert!(!tests.contains("Other/Consumer.cs"));
    let shared = selected("Lib/Shared.cs");
    assert!(shared.contains("Specs/Local.cs"));
    assert!(shared.contains("Other/Consumer.cs"));
    assert!(selected("Lib/Hook.cs").contains("Other/Consumer.cs"));
}

#[test]
fn unresolved_project_reference_keeps_the_wider_plan() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    std::fs::copy(
        root.join("Uncertain.csproj.sample"),
        root.join("Other/Other.csproj"),
    )
    .unwrap();
    assert!(plan_files(root, "Specs/Hook.cs").contains("Other/Consumer.cs"));
}

#[test]
fn nested_partial_without_access_inherits_the_other_parts_public_visibility() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    // Outer alone can connect the files. Check the actual member index too.
    let output = run(&[
        "symbols",
        "--root",
        root.to_str().unwrap(),
        "Specs/More.cs",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let exports = report["files"][0]["exports"].as_array().unwrap();
    for name in ["Inner", "Limit", "ReadLimit"] {
        assert!(
            exports.iter().any(|entry| entry["name"] == name),
            "{report}"
        );
    }
    assert!(plan_files(root, "Specs/More.cs").contains("Specs/UsesInner.cs"));
}

#[test]
fn later_route_path_through_the_same_linked_source_keeps_the_consumer() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    std::fs::copy(root.join("Relay.cs.sample"), root.join("Specs/Relay.cs")).unwrap();
    std::fs::copy(root.join("Shared.cs.sample"), root.join("Lib/Shared.cs")).unwrap();
    // Hook -> Shared is native. Hook -> Relay -> Shared crosses a route edge.
    for changed in ["Specs/Relay.cs", "Specs/Hook.cs"] {
        assert!(
            plan_files(root, changed).contains("Other/Consumer.cs"),
            "{changed}"
        );
    }
}

fn private_symbols(root: &Path, extra: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "symbols",
        "--root",
        root.to_str().unwrap(),
        "Specs/PrivatePart.cs",
        "--json",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn private_nested_symbols_retain_their_kinds_and_lines() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let report = private_symbols(fixture.path(), &[]);
    let expected = [
        ("Calculate", "function", 4),
        ("Choice", "enum", 10),
        ("Container", "class", 2),
        ("Current", "property", 5),
        ("DefinesHelpers", "function", 13),
        ("Helper", "class", 3),
        ("IWorker", "interface", 9),
        ("Limit", "const", 6),
        ("Notify", "delegate", 12),
        ("Payload", "class", 11),
        ("State", "struct", 8),
    ]
    .map(|(name, kind, line)| serde_json::json!({"name":name, "kind":kind, "line":line}));
    assert_eq!(report["files"][0]["exports"], serde_json::json!(expected));
    let tests = plan_files(fixture.path(), "Specs/PrivatePart.cs");
    assert!(tests.contains("Specs/CallerPart.cs"));
    assert!(!tests.contains("Specs/Unrelated.cs"));
}

#[test]
fn private_signature_impact_only_reaches_sibling_parts() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    std::fs::copy(
        root.join("OtherPart.cs.sample"),
        root.join("Specs/OtherPart.cs"),
    )
    .unwrap();
    for name in ["Helper", "Calculate", "Current", "Limit"] {
        let report = private_symbols(root, &["--mode", "signature-impact", "--symbol", name]);
        assert_eq!(report["definition"]["symbol"], name);
        assert_eq!(report["productionCallers"], serde_json::json!([]));
        assert_eq!(
            report["testCallers"],
            serde_json::json!([
                {"file":"Specs/CallerPart.cs","depth":1,"via":["dotnet-ref"]}
            ]),
            "{report}"
        );
    }
}

fn assert_visible_names(names: &[&str]) {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-collisions");
    for name in names {
        let output = run(&[
            "symbols",
            "--root",
            fixture.path().to_str().unwrap(),
            "Specs/Names.cs",
            "--mode",
            "signature-impact",
            "--symbol",
            name,
            "--json",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert!(
            report["testCallers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|caller| caller["file"] == "Specs/UsesNames.cs"),
            "{name}: {report}"
        );
    }
}

#[test]
fn visible_names_win_across_kinds_in_either_order() {
    assert_visible_names(&["Item", "Earlier", "Value", "EarlierValue"]);
}

#[test]
fn visible_names_win_across_member_and_type_categories() {
    assert_visible_names(&["Product", "Fetch"]);
}

#[test]
fn linked_compilation_keeps_call_site_and_global_extension_import() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-collisions");
    let output = run(&[
        "call-sites",
        "Lib/Shared.cs",
        "LinkedRead",
        "--root",
        fixture.path().to_str().unwrap(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["callSites"][0]["file"], "Specs/LinkedCaller.cs");
    let output = run(&[
        "symbols",
        "Lib/Shared.cs",
        "--mode",
        "signature-impact",
        "--symbol",
        "LinkedLength",
        "--root",
        fixture.path().to_str().unwrap(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        report["testCallers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|caller| caller["file"] == "Specs/ExtensionCaller.cs"),
        "{report}"
    );
}

#[test]
fn native_linked_input_uses_the_runnable_compilation() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-linked-inputs");
    let root = fixture.path();
    let plan = || {
        // Exercise the static evaluator even on machines with an SDK.
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .env("PATH", root)
            .args([
                "tests",
                "plan",
                "dotnet",
                "--root",
                root.to_str().unwrap(),
                "--environment",
                "ci",
                "--changed-file",
                "App/Decoder.cs",
                "--full-suite-threshold",
                "off",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["fallback_triggered"], false);
        let files = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>();
        let incomplete = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "dotnet-incomplete-project"
                    && warning["file"] == "Sibling/Sibling.csproj"
            });
        (files, incomplete)
    };
    let (mut expected, incomplete) = plan();
    assert!(!incomplete);
    assert_eq!(
        expected,
        [
            "App/Decoder.cs",
            "Imported/Checks.cs",
            "Reference/Checks.cs",
            "Single/Checks.cs",
            "Wildcard/Checks.cs"
        ]
        .map(String::from)
        .into()
    );
    expected.insert("App/Panel.cs".into());
    for variant in [
        "SharedSibling",
        "ConditionalSibling",
        "UnknownSibling",
        "GlobSibling",
    ] {
        std::fs::copy(
            root.join(format!("{variant}.csproj.sample")),
            root.join("Sibling/Sibling.csproj"),
        )
        .unwrap();
        let (files, incomplete) = plan();
        assert!(files.is_superset(&expected), "{variant}: {files:?}");
        assert_eq!(
            incomplete,
            matches!(variant, "UnknownSibling" | "GlobSibling"),
            "{variant}"
        );
    }
}

fn sibling_selected(source: &str, project: Option<&str>) -> bool {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-linked-inputs");
    let root = fixture.path();
    let install = |sample: &str, destination: &str| {
        std::fs::copy(
            root.join(format!("Observers/{sample}.sample")),
            root.join("Sibling").join(destination),
        )
        .unwrap();
    };
    install(&format!("{source}.cs"), "Checks.cs");
    if source == "Caller" {
        install("Reader.cs", "Reader.cs");
    }
    if let Some(project) = project {
        install(&format!("{project}.csproj"), "Sibling.csproj");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root)
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.to_str().unwrap(),
            "--environment",
            "ci",
            "--changed-file",
            "App/Decoder.cs",
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    let targets = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|test| test["targets"].as_array().unwrap())
        .map(|target| target["config"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert!(targets.contains("Single/Single.csproj"), "{plan}");
    targets.contains("Sibling/Sibling.csproj")
}

#[test]
fn native_linked_input_keeps_runtime_observers() {
    assert!(!sibling_selected("Data", None));
    assert!(!sibling_selected("OtherSource", None));
    for source in [
        "Literal", "Relative", "Root", "Caller", "Glob", "Process", "Assembly", "Binary",
    ] {
        assert!(sibling_selected(source, None), "{source}");
    }
}

#[test]
fn native_linked_input_keeps_output_and_build_dependencies() {
    assert!(!sibling_selected("Data", Some("Other")));
    for project in [
        "Hint", "Path", "Package", "Build", "Run", "Props", "Targets", "Dynamic",
    ] {
        assert!(sibling_selected("Data", Some(project)), "{project}");
    }
}
