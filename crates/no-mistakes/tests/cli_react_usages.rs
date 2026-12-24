use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn react_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/react-traits-usages")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn react_usages_json_reports_callsites_props_and_sections() {
    let root = react_fixture("basic");
    let output = run(&[
        "react",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "usages",
        "app/components/button.tsx#Button",
    ]);
    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["target"]["symbol"], "Button");
    assert_eq!(json["callsites"].as_array().unwrap().len(), 5);
    let spread = json["callsites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["file"] == "app/pages/dashboard.tsx")
        .unwrap();
    assert_eq!(spread["hasSpread"], true);
    assert_eq!(json["stories"][0], "app/components/button.stories.tsx");
    assert_eq!(json["tests"][0], "app/components/button.test.tsx");
    assert_eq!(json["propTypes"][0], "ButtonProps");
}

/// The callsite files of `target`, and its stories and tests.
fn importers(fixture: &str, target: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let root = react_fixture(fixture);
    let root = root.to_str().unwrap();
    let output = run(&["react", "--root", root, "--json", "usages", target]);
    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files = |value: &serde_json::Value| -> Vec<String> {
        let rows = value.as_array().unwrap().iter();
        rows.map(|row| row.get("file").unwrap_or(row).as_str().unwrap().to_string())
            .collect()
    };
    (
        files(&json["callsites"]),
        files(&json["stories"]),
        files(&json["tests"]),
    )
}

#[test]
fn react_usages_follows_aliases_workspace_packages_and_barrels() {
    let (callsites, stories, tests) = importers("imports", "src/Button.tsx#Button");
    assert_eq!(
        callsites,
        [
            "src/Alias.tsx",
            "src/BaseUrl.tsx",
            "src/Button.stories.tsx",
            "src/Button.test.tsx",
            "src/Emitted.tsx",
            "src/JsxEmitted.tsx",
            "src/NsButton.tsx",
            "src/NsReboundButton.tsx",
            "src/ViaBarrel.tsx",
            "src/ViaLoop.tsx",
            "src/ViaNamespace.tsx",
            "src/ViaRebound.tsx",
            "src/ViaStar.tsx",
        ]
    );
    assert_eq!(stories, ["src/Button.stories.tsx"]);
    assert_eq!(tests, ["src/Button.test.tsx"]);

    let (defaults, ..) = importers("imports", "src/Card.tsx#default");
    assert_eq!(
        defaults,
        [
            "src/DefaultAlias.tsx",
            "src/NsCard.tsx",
            "src/NsReboundCard.tsx",
            "src/ViaBarrel.tsx",
            "src/ViaRebound.tsx"
        ]
    );
    let (workspace, ..) = importers("imports", "packages/ui/src/Badge.tsx#Badge");
    assert_eq!(workspace, ["packages/app/src/Workspace.tsx"]);
}

#[test]
fn react_usages_keeps_a_same_named_component_apart() {
    let (button, ..) = importers("imports", "src/other/Button.tsx#Button");
    assert_eq!(button, ["src/OtherAlias.tsx", "src/OtherBarrel.tsx"]);
    let (card, ..) = importers("imports", "src/other/Card.tsx#default");
    assert_eq!(card, ["src/OtherAlias.tsx"]);
    let (badge, ..) = importers("imports", "packages/other/src/Badge.tsx#Badge");
    assert_eq!(badge, ["packages/app/src/OtherWorkspace.tsx"]);
}

#[test]
fn react_usages_reads_a_dotted_file_name_as_part_of_the_name() {
    let (plain, ..) = importers("suffixes", "src/Button.tsx#Button");
    assert_eq!(plain, ["src/Plain.tsx"]);
    let (client, ..) = importers("suffixes", "src/Button.client.tsx#Button");
    assert_eq!(client, ["src/Button.tsx", "src/Toolbar.tsx"]);
    let (server, ..) = importers("suffixes", "src/Button.server.tsx#Button");
    assert_eq!(server, ["src/Server.tsx"]);
}

#[test]
fn react_usages_missing_target_file_errors() {
    let root = react_fixture("basic");
    let output = run(&[
        "react",
        "--root",
        root.to_str().unwrap(),
        "usages",
        "app/components/missing.tsx",
    ]);
    assert!(!output.status.success());
}

#[test]
fn react_usages_takes_the_first_property_of_a_namespace_as_the_export() {
    let callsites = |target| importers("namespaces", target).0;
    assert!(callsites("src/Title.tsx#Title").is_empty());
    assert_eq!(callsites("src/Dialog.tsx#Dialog"), ["src/Page.tsx"]);
    assert_eq!(
        callsites("src/parts/Title.tsx#Title"),
        ["src/PartsPage.tsx"]
    );
}

#[test]
fn react_usages_does_not_pass_a_default_export_through_a_star() {
    let tests = |target| importers("namespaces", target).2;
    assert_eq!(tests("src/Card.tsx#default"), ["src/named.test.tsx"]);
    assert_eq!(tests("src/Card.tsx#cardSizes"), ["src/sizes.test.tsx"]);
    assert_eq!(
        tests("src/Card.tsx"),
        ["src/named.test.tsx", "src/sizes.test.tsx"]
    );
}

#[test]
fn react_usages_resolves_with_the_tsconfig_of_a_nested_package() {
    let callsites = |target| importers("imports", target).0;
    assert_eq!(
        callsites("packages/nested/src/Button.tsx#Button"),
        ["packages/nested/src/Use.tsx"]
    );
    assert!(!callsites("src/Button.tsx#Button")
        .iter()
        .any(|file| file.starts_with("packages/nested/")));
}

#[test]
fn react_usages_follows_a_namespace_reached_through_a_namespace_import() {
    let callsites = importers("namespaces", "src/Button.tsx#Button").0;
    assert_eq!(callsites, ["src/AllPage.tsx"]);
}

#[test]
fn react_usages_says_that_the_prop_types_of_a_broken_target_are_unknown() {
    let root = react_fixture("broken-target");
    let usages = |sections: &str| {
        let output = run(&[
            "react",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "usages",
            "lib/Broken.tsx",
            "--scan",
            "src/**/*.tsx",
            "--include",
            sections,
        ]);
        assert!(output.status.success());
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let report = usages("props");
    assert_eq!(report["callsites"][0]["file"], "src/Page.tsx");
    assert_eq!(report["propTypes"], serde_json::json!([]));
    assert_eq!(report["propTypesError"], "cannot parse the file");
    assert!(usages("stories").get("propTypesError").is_none());
}

#[test]
fn react_usages_reads_the_prop_types_of_a_js_component_with_jsx() {
    let root = react_fixture("js-target");
    for (target, prop_types, error) in [
        ("Button", serde_json::json!([]), None),
        ("Card", serde_json::json!(["CardProps"]), None),
        (
            "Broken",
            serde_json::json!([]),
            Some("cannot parse the file"),
        ),
    ] {
        let page = format!("src/{target}Page.tsx");
        let output = run(&[
            "react",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "usages",
            &format!("lib/{target}.js"),
            "--scan",
            &page,
        ]);
        assert!(output.status.success());
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["callsites"][0]["file"], page, "{target}");
        assert_eq!(report["propTypes"], prop_types, "{target}");
        assert_eq!(
            report
                .get("propTypesError")
                .and_then(|error| error.as_str()),
            error,
            "{target}"
        );
    }
}
