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
