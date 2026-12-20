use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::call_sites::{run_json as call_json, CallSitesArgs};
use no_mistakes::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
use no_mistakes::codebase::symbols::{run_json as symbols_json, Include, SymbolsArgs, SymbolsMode};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lang-frontends/non-ts-symbols")
}

fn parse(text: String) -> Value {
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn batch_reports(root: &Path, reports: Value) -> (Vec<Value>, [Option<u64>; 3]) {
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output =
        no_mistakes::diagnostics::with_observer(Some(std::sync::Arc::clone(&observer)), || {
            crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                json!({ "root": root, "reports": reports }).to_string(),
            ))
        })
        .unwrap();
    let envelope: Value = parse(output);
    let results = envelope["reports"]
        .as_array()
        .expect("reports")
        .iter()
        .map(|entry| entry["result"].clone())
        .collect();
    let work = observer.snapshot().work;
    (
        results,
        [
            work.get("lang_frontends.file_extractions").copied(),
            work.get("swift_frontends.file_extractions").copied(),
            work.get("dotnet_frontends.file_extractions").copied(),
        ],
    )
}

#[test]
fn non_ts_analyze_project_matches_cli_and_standalone_napi() {
    let root = root();
    let root_str = root.display().to_string();
    let cases = [
        (
            "rustpkg/src/greeter.rs",
            "format_greeting",
            "unused_greeting",
        ),
        (
            "swift/Sources/App/Greeter.swift",
            "formatGreeting",
            "unusedSwiftFunc",
        ),
        ("dotnet/App/Greeter.cs", "FormatGreeting", "UnusedMethod"),
    ];
    for (file, live, dead) in cases {
        let cli_syms = parse(
            symbols_json(SymbolsArgs {
                files: vec![PathBuf::from(file)],
                root: Some(root.clone()),
                tsconfig: None,
                config: None,
                mode: SymbolsMode::List,
                symbol: None,
                kinds: Vec::new(),
                include: Include::Exports,
                format: Some(Format::Json),
                json: true,
                timings: false,
            })
            .unwrap(),
        );
        let cli_impact = parse(
            symbols_json(SymbolsArgs {
                files: vec![PathBuf::from(file)],
                root: Some(root.clone()),
                tsconfig: None,
                config: None,
                mode: SymbolsMode::SignatureImpact,
                symbol: Some(live.to_string()),
                kinds: Vec::new(),
                include: Include::Exports,
                format: Some(Format::Json),
                json: true,
                timings: false,
            })
            .unwrap(),
        );
        let cli_calls = parse(
            call_json(CallSitesArgs {
                file: PathBuf::from(file),
                export_name: live.to_string(),
                root: Some(root.clone()),
                tsconfig: None,
                format: Some(Format::Json),
                json: true,
            })
            .unwrap(),
        );
        let cli_dead = parse(
            dead_json(DeadExportsArgs {
                file: PathBuf::from(file),
                names: vec![dead.to_string(), live.to_string()],
                root: Some(root.clone()),
                tsconfig: None,
                format: Some(Format::Json),
                json: true,
            })
            .unwrap(),
        );
        let napi_syms = parse(
            crate::codebase::symbols_json_impl(json!({ "root": &root_str, "files": [file] }))
                .unwrap(),
        );
        let napi_impact = parse(
            crate::codebase::symbols_json_impl(json!({
                "root": &root_str,
                "files": [file],
                "mode": "signature-impact",
                "symbol": live,
            }))
            .unwrap(),
        );
        let napi_calls = parse(
            crate::queries::call_sites_json_impl(json!({
                "root": &root_str,
                "file": file,
                "exportName": live,
            }))
            .unwrap(),
        );
        let napi_dead = parse(
            crate::queries::dead_exports_json_impl(json!({
                "root": &root_str,
                "file": file,
                "names": [dead, live],
            }))
            .unwrap(),
        );

        let (batch, _) = batch_reports(
            &root,
            json!([
                { "type": "symbols", "files": [file] },
                { "type": "symbols", "files": [file], "mode": "signature-impact", "symbol": live },
                { "type": "callSites", "file": file, "exportName": live },
                { "type": "deadExports", "file": file, "names": [dead, live] },
            ]),
        );
        assert_eq!(cli_syms, napi_syms, "{file} symbols cli vs napi");
        assert_eq!(cli_syms, batch[0], "{file} symbols cli vs batch");
        assert_eq!(cli_impact, napi_impact, "{file} impact cli vs napi");
        assert_eq!(cli_impact, batch[1], "{file} impact cli vs batch");
        assert_eq!(cli_calls, napi_calls, "{file} calls cli vs napi");
        assert_eq!(cli_calls, batch[2], "{file} calls cli vs batch");
        assert_eq!(cli_dead, napi_dead, "{file} dead cli vs napi");
        assert_eq!(cli_dead, batch[3], "{file} dead cli vs batch");
    }
}

#[test]
fn mixed_batch_reuses_language_extractions_and_guards_effects() {
    let root = root();
    let (batch, counts) = batch_reports(
        &root,
        json!([
            { "type": "symbols", "files": ["rustpkg/src/greeter.rs"], "kinds": ["function"] },
            { "type": "callSites", "file": "rustpkg/src/greeter.rs", "exportName": "format_greeting" },
            { "type": "symbols", "files": ["rustpkg/src/greeter.rs"], "mode": "signature-impact", "symbol": "format_greeting" },
            { "type": "symbols", "files": ["swift/Sources/App/Greeter.swift"], "kinds": ["macro"] },
            { "type": "callSites", "file": "swift/Sources/App/Greeter.swift", "exportName": "formatGreeting" },
            { "type": "symbols", "files": ["dotnet/App/Greeter.cs"], "kinds": ["delegate"] },
            { "type": "callSites", "file": "dotnet/App/Greeter.cs", "exportName": "FormatGreeting" },
            { "type": "symbols", "files": ["ts/entry.ts"] },
            { "type": "effects", "kind": "telemetry", "entry": "ts/entry.ts" },
        ]),
    );
    assert_eq!(batch.len(), 9);
    assert_eq!(batch[0]["files"][0]["exports"].as_array().unwrap().len(), 3);
    assert_eq!(batch[3]["files"][0]["exports"][0]["name"], "greetingMacro");
    assert_eq!(
        batch[5]["files"][0]["exports"][0]["name"],
        "GreetingFormatter"
    );
    assert_eq!(batch[8]["callSites"].as_array().unwrap().len(), 1);
    assert_eq!(
        counts[0],
        Some(6),
        "rust files must be extracted once per batch"
    );
    assert_eq!(
        counts[1],
        Some(4),
        "swift files must be extracted once per batch"
    );
    assert_eq!(
        counts[2],
        Some(3),
        "dotnet files must be extracted once per batch"
    );

    let err = crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": &root,
            "reports": [{ "type": "effects", "kind": "telemetry", "entry": "rustpkg/src/lib.rs" }],
        })
        .to_string(),
    ))
    .unwrap_err()
    .reason;
    assert!(
        err.contains("effects only analyzes TypeScript/JavaScript entry files")
            && err.contains("rust"),
        "{err}"
    );
}

#[test]
fn unsupported_language_signature_impact_fails_in_analyze_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends/language-symbols");
    let err = crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": &root,
            "reports": [{
                "type": "symbols",
                "files": ["python/greeter.py"],
                "mode": "signature-impact",
                "symbol": "Greeter",
            }],
        })
        .to_string(),
    ))
    .unwrap_err()
    .reason;
    assert!(err.contains("signature-impact"), "{err}");
    assert!(err.contains("python"), "{err}");
}
