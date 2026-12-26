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
fn frontend_missing_paths_reject_typos_but_accept_existing_files() {
    let root = react_fixture("basic");
    let root = root.to_str().unwrap();
    let component = "app/components/button.tsx";
    for command in [
        vec!["react", "analyze"],
        vec!["react", "check"],
        vec!["react", "usages", component, "--scan"],
        vec![
            "data-pw",
            "absent-selector",
            "--attribute",
            "data-pw",
            "--scan",
        ],
    ] {
        let query = |file| {
            let mut args = command.clone();
            args.extend([file, "--root", root]);
            run(&args)
        };
        let valid = query(component);
        assert!(
            valid.status.success(),
            "{command:?}: {}",
            String::from_utf8_lossy(&valid.stderr)
        );
        let missing = query("Missing.tsx");
        assert_eq!(missing.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&missing.stderr);
        assert!(stderr.contains("not a file: Missing.tsx"), "{stderr}");
    }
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
fn react_usages_reads_js_files_with_jsx_and_names_a_broken_one() {
    let root = react_fixture("js-jsx");
    let usages = |scan: &[&str]| {
        let mut args = vec![
            "react",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "usages",
        ];
        args.push("lib/Button.js#Button");
        args.extend(scan);
        let output = run(&args);
        assert!(output.status.success());
        let stderr = String::from_utf8(output.stderr.clone()).unwrap();
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        (report, stderr)
    };
    let (report, stderr) = usages(&[]);
    let files: Vec<_> = report["callsites"].as_array().unwrap().iter().collect();
    let files: Vec<_> = files
        .iter()
        .map(|site| site["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "src/BarrelPage.tsx",
            "src/JsPage.js",
            "src/ModulePage.mjs",
            "src/ReturnPage.js",
            "src/TsxPage.tsx"
        ]
    );
    assert_eq!(report["incompleteFiles"].as_array().unwrap().len(), 1);
    assert_eq!(report["incompleteFiles"][0]["file"], "src/BrokenPage.js");
    assert!(stderr.contains("warning: src/BrokenPage.js:"), "{stderr}");

    let (report, _) = usages(&["--scan", "src/*.mjs"]);
    assert_eq!(report["callsites"][0]["file"], "src/ModulePage.mjs");

    // The page imports a second `.js` component, which is outside the scan.
    let (report, stderr) = usages(&["--scan", "src/TsxPage.tsx"]);
    assert_eq!(report["callsites"][0]["file"], "src/TsxPage.tsx");
    assert!(report.get("incompleteFiles").is_none());
    assert!(!stderr.contains("warning"), "{stderr}");
}

#[test]
fn react_usages_names_a_target_it_cannot_parse_and_a_dangling_link() {
    let root = react_fixture("unread-target");
    let usages = |scan: &str, include: &str| {
        let output = run(&[
            "react",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "usages",
            "lib/Broken.tsx#Broken",
            "--scan",
            scan,
            "--include",
            include,
        ]);
        assert!(output.status.success());
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        (report, String::from_utf8(output.stderr).unwrap())
    };

    let (report, stderr) = usages("src/UsesBroken.tsx", "props");
    assert_eq!(report["callsites"][0]["file"], "src/UsesBroken.tsx");
    assert_eq!(report["propTypes"], serde_json::json!([]));
    let unread = &report["incompleteFiles"][0];
    assert_eq!(unread["file"], "lib/Broken.tsx");
    assert_eq!(unread["reason"], "parse-error");
    assert!(stderr.contains("warning: lib/Broken.tsx:"), "{stderr}");

    // Without prop types, nothing in the answer depends on the target's text.
    let (report, _) = usages("src/UsesBroken.tsx", "tests");
    assert!(report.get("incompleteFiles").is_none());

    let (report, stderr) = usages("src/*", "tests");
    assert_eq!(report["callsites"].as_array().unwrap().len(), 1);
    let unread = &report["incompleteFiles"][0];
    assert_eq!(unread["file"], "src/GonePage.js");
    assert_eq!(unread["reason"], "operational-error");
    assert!(stderr.contains("warning: src/GonePage.js: "), "{stderr}");
}

#[test]
fn react_usages_and_storybook_agree_on_barrel_reexports() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &manifest_dir
            .join("../../test-cases/rules/require-storybook-stories/fixture/barrel-reexports"),
    );
    let config = no_mistakes::codebase::ts_resolver::normalize_path(&manifest_dir.join(
        "../../test-cases/rules/require-storybook-stories/configs/stories-named-exports.yml",
    ));
    let root_str = root.to_str().unwrap();

    let check_out = run(&[
        "check",
        "--root",
        root_str,
        "--config",
        config.to_str().unwrap(),
        "--format",
        "json",
        "--lock-timeout",
        "120",
    ]);
    assert_eq!(check_out.status.code(), Some(1));
    let check_json: serde_json::Value = serde_json::from_str(&stdout(&check_out)).unwrap();
    let mut uncovered: Vec<&str> = check_json["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    uncovered.sort_unstable();
    assert_eq!(
        uncovered,
        [
            "components/Alert.tsx#Alert",
            "components/Ghost.tsx#Ghost",
            "components/Note.tsx#Note",
            "components/Tabs.tsx#TabList",
            "stories/barrel.stories.tsx#All",
        ]
    );

    for (file, symbol, renders_story, lists_story) in [
        ("Alert", "Alert", false, false),
        ("Badge", "Badge", true, true),
        ("Button", "Button", true, true),
        ("Chip", "Chip", true, true),
        ("Field", "Field", true, true),
        ("Ghost", "Ghost", false, false),
        ("Hint", "Hint", false, false),
        ("Note", "Note", false, false),
        ("Panel", "Panel", true, true),
        ("Tabs", "Tabs", true, true),
        ("Tabs", "TabList", false, true),
        ("Tag", "Tag", true, true),
    ] {
        let target = format!("components/{file}.tsx#{symbol}");
        let output = run(&["react", "--root", root_str, "--json", "usages", &target]);
        assert!(output.status.success(), "{target} failed");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let callsites: Vec<&str> = report["callsites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["file"].as_str().unwrap())
            .collect();
        let stories: Vec<&str> = report["stories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_str().unwrap())
            .collect();
        let expected_callsites: &[&str] = if renders_story {
            &["stories/barrel.stories.tsx"]
        } else {
            &[]
        };
        let expected_stories: &[&str] = if lists_story {
            &["stories/barrel.stories.tsx"]
        } else {
            &[]
        };
        assert_eq!(callsites, expected_callsites, "callsites for {target}");
        assert_eq!(stories, expected_stories, "stories for {target}");
        if symbol == "Field" {
            assert_eq!(
                report["callsites"][0]["props"],
                serde_json::json!(["label"]),
                "props for {target}"
            );
        }
    }
}

#[test]
fn frontend_missing_paths_playwright_cli() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright");
    for (command, valid) in [
        ("related", "app/Widget.tsx"),
        ("tests", "tests/home.spec.ts"),
    ] {
        let query = |file| {
            run(&[
                "playwright",
                command,
                file,
                "--root",
                root.to_str().unwrap(),
                "--json",
            ])
        };
        let clean = query(valid);
        assert!(clean.status.success(), "{clean:?}");
        let typo = query("mistyped.tsx");
        assert_eq!(typo.status.code(), Some(2), "{typo:?}");
        assert!(String::from_utf8_lossy(&typo.stderr).contains("not a file: mistyped.tsx"));
    }
}

#[test]
fn react_route_targets_distinguish_literal_paths_from_classes() {
    let root = react_fixture("route-targets");
    for command in [
        vec!["analyze"],
        vec!["check", "--assert-no-fetch"],
        vec!["usages", "app/Widget.tsx#Widget", "--scan"],
    ] {
        for (target, expected) in [
            ("app/[slug]", Some("app/[slug]/page.tsx")),
            ("app/[slug]/page.tsx", Some("app/[slug]/page.tsx")),
            ("[slug]/page.tsx", Some("app/[slug]/page.tsx")),
            ("app/[ab]/page.tsx", Some("app/a/page.tsx")),
            ("app/[xy]/page.tsx", None),
        ] {
            let output = Command::new(bin())
                .arg("react")
                .args(&command)
                .args([target, "--json", "--root"])
                .arg(&root)
                .output()
                .unwrap();
            let violation = command[0] == "check" && expected.is_some();
            assert_eq!(
                output.status.code(),
                Some(i32::from(violation)),
                "{output:?}"
            );
            let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let rows = report
                .get("callsites")
                .unwrap_or(&report)
                .as_array()
                .unwrap();
            let files: Vec<_> = rows
                .iter()
                .map(|row| row["file"].as_str().unwrap())
                .collect();
            assert_eq!(
                files,
                expected.into_iter().collect::<Vec<_>>(),
                "{command:?} {target}"
            );
        }
        let output = Command::new(bin())
            .arg("react")
            .args(&command)
            .args(["app/[slug]/typo.tsx", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("not a file: app/[slug]/typo.tsx"));
    }
}
