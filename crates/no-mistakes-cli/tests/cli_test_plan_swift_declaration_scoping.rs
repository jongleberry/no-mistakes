// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-declaration-scoping"),
    )
}

fn plan_swift(root: &std::path::Path, changed_file: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "plan",
        "swift",
        "--full-suite-threshold",
        "off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed_file,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn swift_leaf_test_locals_and_private_decls_do_not_select_sibling_tests() {
    let root = fixture_root();
    let plan = plan_swift(&root, "packages/kit/Tests/KitTests/BillingTests.swift");
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan),
        vec!["packages/kit/Tests/KitTests/BillingTests.swift"]
    );
}

#[test]
fn swift_visible_helpers_select_consumers_and_exclude_private_name_shadows() {
    let root = fixture_root();
    let plan = plan_swift(&root, "packages/kit/Tests/KitTests/SharedHelpers.swift");
    assert_eq!(plan["fallback_triggered"], false);
    let selected = selected_files(&plan);
    assert!(selected.contains(&"packages/kit/Tests/KitTests/HelperConsumerTests.swift"));
    assert!(
        !selected.contains(&"packages/kit/Tests/KitTests/PrivateNameTests.swift"),
        "private/local helper names must not select PrivateNameTests: {selected:?}"
    );
}

#[test]
fn swift_unparseable_helper_falls_back_to_wider_declaration_scan() {
    let root = fixture_root();
    let plan = plan_swift(&root, "packages/kit/Tests/KitTests/FallbackHelper.swift");
    assert_eq!(plan["fallback_triggered"], false);
    let selected = selected_files(&plan);
    assert!(
        selected.contains(&"packages/kit/Tests/KitTests/FallbackConsumerTests.swift"),
        "syntax-error fallback must preserve wider selection: {selected:?}"
    );
}

fn symbol_names(file: &str) -> Vec<String> {
    let root = fixture_root();
    let output = run(&[
        "symbols",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        file,
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    report["files"][0]["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn swift_symbols_exclude_private_and_local_bindings_and_keep_private_set() {
    let names = symbol_names("packages/kit/Sources/Kit/Models.swift");
    for kept in [
        "Payload",
        "body",
        "Counter",
        "count",
        "label",
        "stage",
        "increment",
        "computedLabel",
        "resetCounter",
        "defaultBanner",
        "formatBanner",
    ] {
        assert!(
            names.iter().any(|name| name == kept),
            "missing `{kept}` in {names:?}"
        );
    }
    for dropped in [
        "step",
        "draft",
        "zero",
        "trimmed",
        "internalSecret",
        "internalAudit",
        "hiddenExtensionHelper",
        "privateBanner",
        "filePrivateBanner",
        "PrivateBox",
        "boxValue",
    ] {
        assert!(
            !names.iter().any(|name| name == dropped),
            "unexpected `{dropped}` in {names:?}"
        );
    }
}

#[test]
fn swift_extensions_of_file_local_types_do_not_export_the_type_or_members() {
    let names = symbol_names("packages/kit/Tests/KitTests/SharedHelpers.swift");
    assert!(names.iter().any(|name| name == "describeRecord"));
    for hidden in ["LocalStub", "reset", "LocalCache", "clearCache"] {
        assert!(
            !names.iter().any(|name| name == hidden),
            "{hidden}: {names:?}"
        );
    }
}

#[test]
fn swift_private_alias_extensions_keep_consumers_of_the_visible_type() {
    let file = "packages/kit/Tests/KitTests/AliasHelpers.swift";
    let plan = plan_swift(&fixture_root(), file);
    assert_eq!(plan["fallback_triggered"], false);
    assert!(selected_files(&plan).contains(&"packages/kit/Tests/KitTests/AliasConsumerTests.swift"));
    let names = symbol_names(file);
    // Alias resolution is conservative even for a file-local underlying type.
    for member in ["describeAlias", "localAliasMethod"] {
        assert!(
            names.iter().any(|name| name == member),
            "{member}: {names:?}"
        );
    }
}

#[test]
fn swift_conditional_and_qualified_extensions_keep_visible_members() {
    let names = symbol_names("packages/kit/Tests/KitTests/ConditionalHelpers.swift");
    assert!(!names.iter().any(|name| name == "stillHidden"), "{names:?}");
    for member in ["nestedLabel", "aliasLabel", "conditionalLabel"] {
        assert!(
            names.iter().any(|name| name == member),
            "{member}: {names:?}"
        );
    }
}
