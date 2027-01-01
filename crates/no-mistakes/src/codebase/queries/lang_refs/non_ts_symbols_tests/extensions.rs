use super::{caller_files, impact_val, symbol_args};
use crate::cli::Format;
use crate::codebase::symbols::SymbolsMode;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-extension-callers",
    )
}

#[test]
fn csharp_extension_callers_require_visible_overload_and_preserve_direct_calls() {
    let report = impact_val(&fixture(), "Lib/Scale.cs", "Twice");
    let production = &report["productionCallers"];
    assert_eq!(
        caller_files(production),
        ["Lib/Direct.cs", "Lib/Imported.cs", "Lib/Same.cs"]
    );
    assert!(production[0].get("possible").is_none());
    assert_eq!(production[1]["possible"], true);
    assert_eq!(production[2]["possible"], true);
    let tests = &report["testCallers"];
    assert_eq!(caller_files(tests), ["Tests/Checks.cs"]);
    assert_eq!(tests[0]["possible"], true);
    assert_eq!(tests[0]["depth"], 1);
}

#[test]
fn csharp_extension_callers_accept_params_and_label_text() {
    let mut args = symbol_args(&fixture(), "Lib/Scale.cs");
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("Add".into());
    let mut text = Vec::new();
    super::super::signature_impact::write_signature_impact(&args, None, Format::Md, &mut text)
        .unwrap();
    assert!(String::from_utf8(text)
        .unwrap()
        .contains("`Tests/Variadic.cs` (possible)"));
}

#[test]
fn csharp_extension_callers_preserve_visible_calls_and_suggest_tests() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/extension-visibility",
    );
    let report = impact_val(&root, "Lib/Measure.cs", "Read");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["Lib/External.cs", "Lib/Wrapper.cs"]
    );
    assert_eq!(
        caller_files(&report["testCallers"]),
        ["Tests/ReadingTests.cs"]
    );
    for group in ["productionCallers", "testCallers"] {
        for caller in report[group].as_array().unwrap() {
            assert_eq!(caller["possible"], true);
        }
    }
    let suggestions = &report["suggestedTests"];
    assert_eq!(
        caller_files(suggestions),
        ["Tests/ReadingTests.cs", "Tests/WrapperTests.cs"]
    );
    assert_eq!(suggestions[0]["depth"], 1);
    assert_eq!(suggestions[1]["depth"], 2);
    for test in suggestions.as_array().unwrap() {
        assert!(test.get("possible").is_none());
    }
}

#[test]
fn csharp_extension_callers_lookup_precedes_instance_exclusion() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/extension-owner-lookup",
    );
    let report = impact_val(&root, "Lib/Extensions.cs", "Read");
    // Each spelling has a separate file: an unrelated possible call cannot
    // rescue a missing caller. Qualified and ImportedOnly call real methods.
    assert_eq!(
        caller_files(&report["productionCallers"]),
        [
            "Lib/Child.cs",
            "Lib/ConditionalImports.cs",
            "Lib/Created.cs",
            "Lib/External.cs",
            "Lib/Field.cs",
            "Lib/Local.cs",
            "Lib/Parameter.cs",
            "Lib/Property.cs",
            "Lib/Self.cs",
        ]
    );
    assert!(report["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .all(|row| row["possible"] == true));
    assert_eq!(
        caller_files(&report["testCallers"]),
        ["Tests/ConditionalTests.cs"]
    );
    assert_eq!(report["testCallers"][0]["possible"], true);
    let suggestions = caller_files(&report["suggestedTests"]);
    for path in [
        "Tests/ConditionalTests.cs",
        "Tests/ParameterTests.cs",
        "Tests/RoutedTests.cs",
    ] {
        assert!(suggestions.contains(&path), "{suggestions:?}");
    }
}

#[test]
fn csharp_extension_receivers_require_applicable_instance() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/extension-receivers",
    );
    let report = impact_val(&root, "Lib/Extensions.cs", "Read");
    // Separate files keep each possible call independent. Controls.cs has
    // genuine instance calls with zero, literal and bound string arguments.
    let callers = &report["productionCallers"];
    assert_eq!(
        caller_files(callers),
        [
            "Lib/Conditional.cs",
            "Lib/Literal.cs",
            "Lib/Nested.cs",
            "Lib/Unknown.cs",
        ]
    );
    assert!(callers
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["possible"] == true));
}

#[test]
fn linked_compilation_extension_survives_instance_in_other_project() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/linked-compilations",
    );
    let report = impact_val(&root, "A/Receiver.cs", "Read");
    assert_eq!(caller_files(&report["productionCallers"]), ["Caller.cs"]);
}
