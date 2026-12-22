use super::*;
use std::collections::BTreeSet;

fn plan(fixture: &str, changed: &str) -> serde_json::Value {
    let root = saved_fixture::materialize("test-plan", fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            changed,
            "--global-config-fallback",
            "false",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &serde_json::Value) -> BTreeSet<(String, BTreeSet<String>)> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            let file = test["test_file"].as_str().unwrap().to_string();
            let configs = test["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|target| target["config"].as_str().unwrap().to_string())
                .collect();
            (file, configs)
        })
        .collect()
}

fn warning_text(plan: &serde_json::Value) -> String {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] != "dotnet-msbuild-fallback")
        .map(|warning| {
            format!(
                "{} {}",
                warning["file"].as_str().unwrap_or(""),
                warning["message"].as_str().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn directory_prefix_selects_inside_the_directory_only() {
    let inside = plan("msbuild-include-boundaries", "linked/InsideTests.cs");
    assert_eq!(
        selected(&inside),
        [(
            "linked/InsideTests.cs".to_string(),
            ["directory/Directory.csproj".to_string()].into()
        )]
        .into()
    );
    let outside = plan("msbuild-include-boundaries", "linked-old/OtherTests.cs");
    assert!(selected(&outside).is_empty(), "{outside}");
}

#[test]
fn partial_component_prefix_selects_the_matching_file() {
    let suite = plan("msbuild-include-boundaries", "linked/SuiteTests.cs");
    assert_eq!(
        selected(&suite),
        [(
            "linked/SuiteTests.cs".to_string(),
            [
                "directory/Directory.csproj".to_string(),
                "partial/Partial.csproj".to_string()
            ]
            .into()
        )]
        .into()
    );
}

#[test]
fn expanded_list_keeps_a_linked_file_outside_the_project() {
    let second = plan("msbuild-include-boundaries", "other/SecondTests.cs");
    assert_eq!(
        selected(&second),
        [(
            "other/SecondTests.cs".to_string(),
            ["list/List.csproj".to_string()].into()
        )]
        .into()
    );
    assert!(!warning_text(&second).contains("list/List.csproj"));
    let first = plan("msbuild-include-boundaries", "linked/First.cs");
    assert_eq!(
        selected(&first),
        [(
            "linked/First.cs".to_string(),
            [
                "directory/Directory.csproj".to_string(),
                "list/List.csproj".to_string()
            ]
            .into()
        )]
        .into()
    );
    let unlisted = plan("msbuild-include-boundaries", "list/NotListed.cs");
    assert!(selected(&unlisted).is_empty(), "{unlisted}");
}

#[test]
fn skipped_import_warns_and_keeps_the_explicit_file() {
    let missing = plan("msbuild-skipped-imports", "missing/Kept.cs");
    assert_eq!(
        selected(&missing),
        [(
            "missing/Kept.cs".to_string(),
            ["missing/Missing.csproj".to_string()].into()
        )]
        .into()
    );
    let missing_warning = warning_text(&missing);
    assert!(
        missing_warning.contains("missing.props"),
        "{missing_warning}"
    );
    assert!(
        missing_warning.contains("file inventory"),
        "{missing_warning}"
    );

    let unreadable = plan("msbuild-skipped-imports", "unreadable/Kept.cs");
    let unreadable_warning = warning_text(&unreadable);
    assert!(
        unreadable_warning.contains("Broken.props"),
        "{unreadable_warning}"
    );
    assert!(
        unreadable_warning.contains("could not be read"),
        "{unreadable_warning}"
    );

    let kept = plan("msbuild-skipped-imports", "cap/Kept.cs");
    assert_eq!(
        selected(&kept),
        [(
            "cap/Kept.cs".to_string(),
            ["cap/Cap.csproj".to_string()].into()
        )]
        .into()
    );
    let cap_warning = warning_text(&kept);
    assert!(cap_warning.contains("props/65.props"), "{cap_warning}");
    assert!(cap_warning.contains("visit cap"), "{cap_warning}");
    let hidden = plan("msbuild-skipped-imports", "cap-linked/HiddenTests.cs");
    assert!(selected(&hidden).is_empty(), "{hidden}");
}
