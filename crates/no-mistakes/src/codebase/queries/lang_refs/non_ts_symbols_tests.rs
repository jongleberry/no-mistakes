use super::signature_impact::write_signature_impact;
use super::symbols_json;
use crate::cli::Format;
use crate::codebase::queries::call_sites::{run_json as call_json, CallSitesArgs};
use crate::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
use crate::codebase::symbols::{ExportKindArg, Include, SymbolsArgs, SymbolsMode};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let raw = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends/non-ts-symbols");
    raw.canonicalize().unwrap_or(raw)
}

fn malformed_root() -> PathBuf {
    root().join("rustpkg_malformed")
}

fn symbol_args(root: &Path, file: &str) -> SymbolsArgs {
    SymbolsArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root.to_path_buf()),
        tsconfig: None,
        config: None,
        mode: SymbolsMode::List,
        symbol: None,
        kinds: Vec::new(),
        include: Include::Exports,
        format: Some(Format::Json),
        json: true,
        timings: false,
    }
}

fn symbols_val(root: &Path, file: &str, kinds: Vec<ExportKindArg>) -> Value {
    let mut args = symbol_args(root, file);
    args.kinds = kinds;
    serde_json::from_str(&symbols_json(&args).unwrap().expect("lang symbols")).unwrap()
}

fn impact_val(root: &Path, file: &str, symbol: &str) -> Value {
    let mut args = symbol_args(root, file);
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some(symbol.to_string());
    serde_json::from_str(&symbols_json(&args).unwrap().expect("lang impact")).unwrap()
}

fn dead_val(root: &Path, file: &str, names: &[&str]) -> Value {
    serde_json::from_str(
        &dead_json(DeadExportsArgs {
            file: PathBuf::from(file),
            names: names.iter().map(|n| (*n).to_string()).collect(),
            root: Some(root.to_path_buf()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap()
}

fn call_val(root: &Path, file: &str, name: &str) -> Value {
    serde_json::from_str(
        &call_json(CallSitesArgs {
            file: PathBuf::from(file),
            export_name: name.to_string(),
            root: Some(root.to_path_buf()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap()
}

fn export_kind<'a>(report: &'a Value, name: &str) -> &'a str {
    report["files"][0]["exports"]
        .as_array()
        .expect("exports")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing export {name} in {report}"))["kind"]
        .as_str()
        .expect("kind")
}

fn export_names(report: &Value) -> Vec<&str> {
    report["files"][0]["exports"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|row| row["name"].as_str().expect("name"))
                .collect()
        })
        .unwrap_or_default()
}

fn dead_row<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing dead row {name} in {report}"))
}

fn caller_files(list: &Value) -> Vec<&str> {
    list.as_array()
        .expect("array")
        .iter()
        .map(|row| row["file"].as_str().expect("file"))
        .collect()
}

#[test]
fn rust_lowercase_refs_kinds_string_counter_cases_and_impact() {
    let root = root();
    let syms = symbols_val(&root, "rustpkg/src/greeter.rs", Vec::new());
    for (name, kind) in [
        ("format_greeting", "function"),
        ("unused_greeting", "function"),
        ("string_only_fn", "function"),
        ("Greeter", "struct"),
        ("GreetingStyle", "enum"),
        ("Formatter", "interface"),
        ("GreetingResult", "type"),
        ("DEFAULT_PREFIX", "const"),
        ("GLOBAL_COUNTER", "var"),
        ("sub", "module"),
        ("greeting_tag", "macro"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    let funcs = symbols_val(
        &root,
        "rustpkg/src/greeter.rs",
        vec![ExportKindArg::Function],
    );
    assert_eq!(
        export_names(&funcs),
        vec!["format_greeting", "string_only_fn", "unused_greeting"]
    );
    let lib_syms = symbols_val(&root, "rustpkg/src/lib.rs", vec![ExportKindArg::ReExport]);
    assert_eq!(export_names(&lib_syms), vec!["format_greeting"]);

    let dead = dead_val(
        &root,
        "rustpkg/src/greeter.rs",
        &["format_greeting", "unused_greeting", "string_only_fn"],
    );
    assert_eq!(dead_row(&dead, "format_greeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "format_greeting")["importerCount"], 2);
    assert_eq!(dead_row(&dead, "unused_greeting")["referenced"], false);
    assert_eq!(dead_row(&dead, "string_only_fn")["referenced"], false);

    let calls = call_val(&root, "rustpkg/src/greeter.rs", "format_greeting");
    let files = caller_files(&calls["callSites"]);
    assert_eq!(files, vec!["rustpkg/src/lib.rs", "rustpkg/src/service.rs"]);
    assert!(!files.contains(&"rustpkg/src/isolated.rs"));
    let greeter_calls = call_val(&root, "rustpkg/src/greeter.rs", "Greeter");
    assert!(!caller_files(&greeter_calls["callSites"]).contains(&"rustpkg/src/isolated.rs"));
    assert!(
        call_val(&root, "rustpkg/src/greeter.rs", "string_only_fn")["callSites"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let impact = impact_val(&root, "rustpkg/src/greeter.rs", "format_greeting");
    assert_eq!(impact["definition"]["kind"], "function");
    assert!(impact["exports"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["file"] == "rustpkg/src/lib.rs" && e["kind"] == "re-export"));
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        vec!["rustpkg/src/lib.rs", "rustpkg/src/service.rs"]
    );
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["rustpkg/tests/service_test.rs"]
    );
    assert_eq!(impact["suggestedTests"][0]["depth"], 2);

    let greeter_impact = impact_val(&root, "rustpkg/src/greeter.rs", "Greeter");
    assert_eq!(
        caller_files(&greeter_impact["testCallers"]),
        vec!["rustpkg/tests/service_test.rs"]
    );
    let unused_impact = impact_val(&root, "rustpkg/src/greeter.rs", "unused_greeting");
    assert_eq!(unused_impact["warnings"][0]["type"], "no-suggested-tests");
}

#[test]
fn rust_malformed_file_uses_syntax_masked_fallback() {
    let root = malformed_root();
    let syms = symbols_val(&root, "src/lib.rs", Vec::new());
    assert_eq!(export_kind(&syms, "broken_helper"), "function");
    assert_eq!(export_kind(&syms, "broken_macro"), "macro");
    let dead = dead_val(
        &root,
        "src/target.rs",
        &["broken_target", "string_only_malformed"],
    );
    assert_eq!(dead_row(&dead, "broken_target")["referenced"], true);
    assert_eq!(dead_row(&dead, "broken_target")["importerCount"], 2);
    assert_eq!(
        dead_row(&dead, "string_only_malformed")["referenced"],
        false
    );
}

#[test]
fn swift_kinds_masked_strings_macro_lowercase_calls_and_impact() {
    let root = root();
    let file = "swift/Sources/App/Greeter.swift";
    let syms = symbols_val(&root, file, Vec::new());
    for (name, kind) in [
        ("Greeter", "struct"),
        ("GreeterClient", "class"),
        ("GreetingProtocol", "interface"),
        ("GreetingTone", "enum"),
        ("GreetingAlias", "type"),
        ("formatGreeting", "function"),
        ("defaultPrefix", "let"),
        ("currentTone", "var"),
        ("greetingMacro", "macro"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    let macros = symbols_val(&root, file, vec![ExportKindArg::Macro]);
    assert_eq!(export_names(&macros), vec!["greetingMacro"]);

    let dead = dead_val(
        &root,
        file,
        &[
            "formatGreeting",
            "greetingMacro",
            "Greeter",
            "stringOnlySwiftFunc",
            "unusedSwiftFunc",
        ],
    );
    assert_eq!(dead_row(&dead, "formatGreeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "greetingMacro")["referenced"], true);
    assert_eq!(dead_row(&dead, "Greeter")["referenced"], true);
    assert_eq!(dead_row(&dead, "stringOnlySwiftFunc")["referenced"], false);
    assert_eq!(dead_row(&dead, "unusedSwiftFunc")["referenced"], false);

    let impact = impact_val(&root, file, "formatGreeting");
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        vec!["swift/Sources/App/Caller.swift"]
    );
    assert_eq!(
        caller_files(&impact["testCallers"]),
        vec!["swift/Tests/AppTests/GreeterTests.swift"]
    );
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["swift/Tests/AppTests/GreeterTests.swift"]
    );
}

#[test]
fn dotnet_kinds_members_private_exclusion_string_mask_and_impact() {
    let root = root();
    let file = "dotnet/App/Greeter.cs";
    let syms = symbols_val(&root, file, Vec::new());
    for (name, kind) in [
        ("Greeter", "class"),
        ("GreetingBadge", "struct"),
        ("IGreetingService", "interface"),
        ("GreetingMode", "enum"),
        ("GreetingFormatter", "delegate"),
        ("DefaultGreeting", "const"),
        ("GreetingPrefix", "property"),
        ("FormatGreeting", "function"),
        ("UnusedMethod", "function"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    assert!(!export_names(&syms).contains(&"PrivateHelper"));
    let delegates = symbols_val(&root, file, vec![ExportKindArg::Delegate]);
    assert_eq!(export_names(&delegates), vec!["GreetingFormatter"]);

    let dead = dead_val(&root, file, &["FormatGreeting", "UnusedMethod"]);
    assert_eq!(dead_row(&dead, "FormatGreeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "UnusedMethod")["referenced"], false);

    let impact = impact_val(&root, file, "FormatGreeting");
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        vec!["dotnet/App/Caller.cs"]
    );
    assert_eq!(
        caller_files(&impact["testCallers"]),
        vec!["dotnet/App.Tests/GreeterTests.cs"]
    );
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["dotnet/App.Tests/GreeterTests.cs"]
    );
}

#[test]
fn signature_impact_errors_and_formats() {
    let root = root();
    let mut args = symbol_args(&root, "rustpkg/src/greeter.rs");
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("format_greeting".to_string());
    for fmt in [
        Format::Json,
        Format::Yml,
        Format::Paths,
        Format::Md,
        Format::Human,
    ] {
        let mut buf = Vec::new();
        write_signature_impact(&args, None, fmt, &mut buf).unwrap();
        assert!(!buf.is_empty(), "{fmt:?}");
    }

    let mut missing_sym = symbol_args(&root, "rustpkg/src/greeter.rs");
    missing_sym.mode = SymbolsMode::SignatureImpact;
    assert!(symbols_json(&missing_sym).is_err());

    let mut unknown = symbol_args(&root, "rustpkg/src/greeter.rs");
    unknown.mode = SymbolsMode::SignatureImpact;
    unknown.symbol = Some("NoSuch".to_string());
    assert!(symbols_json(&unknown)
        .unwrap_err()
        .to_string()
        .contains("not exported"));

    let mut multi = symbol_args(&root, "rustpkg/src/greeter.rs");
    multi.mode = SymbolsMode::SignatureImpact;
    multi.symbol = Some("Greeter".to_string());
    multi.files.push(PathBuf::from("rustpkg/src/lib.rs"));
    assert!(symbols_json(&multi)
        .unwrap_err()
        .to_string()
        .contains("exactly one"));

    let mut mixed = symbol_args(&root, "rustpkg/src/greeter.rs");
    mixed.files.push(PathBuf::from("ts/entry.ts"));
    assert!(symbols_json(&mixed).is_err());

    let mut py_impact = symbol_args(&root, "python/greeter.py");
    py_impact.mode = SymbolsMode::SignatureImpact;
    py_impact.symbol = Some("Greeter".to_string());
    assert!(symbols_json(&py_impact)
        .unwrap_err()
        .to_string()
        .contains("python"));

    for (arg, expected) in [
        (ExportKindArg::Function, "function"),
        (ExportKindArg::Class, "class"),
        (ExportKindArg::Const, "const"),
        (ExportKindArg::Let, "let"),
        (ExportKindArg::Var, "var"),
        (ExportKindArg::Type, "type"),
        (ExportKindArg::Interface, "interface"),
        (ExportKindArg::Enum, "enum"),
        (ExportKindArg::Default, "default"),
        (ExportKindArg::ReExport, "re-export"),
        (ExportKindArg::Struct, "struct"),
        (ExportKindArg::Module, "module"),
        (ExportKindArg::Macro, "macro"),
        (ExportKindArg::Property, "property"),
        (ExportKindArg::Delegate, "delegate"),
    ] {
        assert_eq!(arg.as_str(), expected);
        assert!(arg.matches_lang_kind(expected));
    }
}

#[test]
fn prepared_lang_entrypoints_match_standalone_queries() {
    let root = root();
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let visible = session.visible_paths(&root);
    let config = session.config(&root, None).unwrap();
    let sources = session.dataset(&root).sources_for(&root);
    let ctx = || super::PreparedLangContext {
        root: &root,
        config: &config,
        visible_paths: &visible,
        sources: &sources,
        session: &session,
    };
    let syms =
        super::symbols_json_with_prepared(&symbol_args(&root, "rustpkg/src/greeter.rs"), ctx())
            .unwrap()
            .unwrap();
    let standalone = symbols_json(&symbol_args(&root, "rustpkg/src/greeter.rs"))
        .unwrap()
        .unwrap();
    assert_eq!(syms, standalone);

    let mut impact = symbol_args(&root, "rustpkg/src/greeter.rs");
    impact.mode = SymbolsMode::SignatureImpact;
    impact.symbol = Some("format_greeting".to_string());
    assert_eq!(
        super::symbols_json_with_prepared(&impact, ctx())
            .unwrap()
            .unwrap(),
        symbols_json(&impact).unwrap().unwrap()
    );
    assert!(
        super::symbols_json_with_prepared(&symbol_args(&root, "ts/entry.ts"), ctx())
            .unwrap()
            .is_none()
    );

    let calls = crate::codebase::queries::call_sites::language_report_with_prepared(
        Path::new("rustpkg/src/greeter.rs"),
        "format_greeting",
        ctx(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        serde_json::to_value(calls).unwrap()["callSites"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(
        crate::codebase::queries::call_sites::language_report_with_prepared(
            Path::new("ts/entry.ts"),
            "run",
            ctx(),
        )
        .unwrap()
        .is_none()
    );

    let dead = crate::codebase::queries::dead_exports::language_report_with_prepared(
        Path::new("rustpkg/src/greeter.rs"),
        &["format_greeting".to_string()],
        ctx(),
    )
    .unwrap()
    .unwrap();
    assert!(!serde_json::to_value(dead).unwrap()["anyDead"]
        .as_bool()
        .unwrap());
    assert!(
        crate::codebase::queries::dead_exports::language_report_with_prepared(
            Path::new("ts/entry.ts"),
            &["run".to_string()],
            ctx(),
        )
        .unwrap()
        .is_none()
    );
}
