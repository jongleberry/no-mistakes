use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::call_sites::{run_json as call_json, CallSitesArgs};
use no_mistakes::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
use no_mistakes::codebase::symbols::{run_json as symbols_json, Include, SymbolsArgs, SymbolsMode};
use serde_json::{json, Value};
use std::path::PathBuf;

mod rust_includes;

fn parse(text: String) -> Value {
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

#[test]
fn language_symbols_call_sites_and_dead_exports_match_cli_and_napi() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends/language-symbols");
    let root_str = root.display().to_string();
    let cases = [
        ("python/greeter.py", "Greeter", "Unused"),
        ("go/greet.go", "Greet", "Unused"),
        ("rustpkg/greeter.rs", "Greeter", "Unused"),
        ("rails/greeter.rb", "Greeter", "Unused"),
        ("php/Greeter.php", "App.Greeter", "Unused"),
        ("java/com/example/Greeter.java", "Greeter", "Unused"),
        ("kotlin/com/example/Greeter.kt", "Greeter", "Unused"),
        ("elixir/greeter.ex", "Greeter", "Unused"),
        ("dartapp/lib/greeter.dart", "Greeter", "Unused"),
        ("swift/Sources/App/Greeter.swift", "Greeter", "Unused"),
        ("dotnet/Greeter.cs", "Greeter", "Unused"),
    ];
    for (file, live, dead_name) in cases {
        let cli_symbols = parse(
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
        let napi_symbols = parse(
            crate::codebase::symbols_json_impl(json!({ "root": &root_str, "files": [file] }))
                .unwrap(),
        );
        assert_eq!(cli_symbols, napi_symbols, "{file}");

        let cli_dead = parse(
            dead_json(DeadExportsArgs {
                file: PathBuf::from(file),
                names: vec![dead_name.to_string(), live.to_string()],
                root: Some(root.clone()),
                tsconfig: None,
                format: Some(Format::Json),
                json: true,
            })
            .unwrap(),
        );
        let napi_dead = parse(
            crate::queries::dead_exports_json_impl(json!({
                "root": &root_str,
                "file": file,
                "names": [dead_name, live],
            }))
            .unwrap(),
        );
        assert_eq!(cli_dead, napi_dead, "{file}");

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
        let napi_calls = parse(
            crate::queries::call_sites_json_impl(json!({
                "root": &root_str,
                "file": file,
                "exportName": live,
            }))
            .unwrap(),
        );
        assert_eq!(cli_calls, napi_calls, "{file}");
    }
}

#[test]
fn unreadable_configured_caller_matches_dead_exports_napi() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/unreadable-language-caller");
    let dead = parse(
        dead_json(DeadExportsArgs {
            file: PathBuf::from("python/greeter.py"),
            names: vec!["Greeter".to_string(), "Unused".to_string()],
            root: Some(root.clone()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    );
    let napi_dead = parse(
        crate::queries::dead_exports_json_impl(json!({
            "root": root.display().to_string(),
            "file": "python/greeter.py",
            "names": ["Greeter", "Unused"],
        }))
        .unwrap(),
    );
    assert_eq!(dead, napi_dead);
}

#[test]
fn rust_reexport_signature_impact_matches_cli_napi_and_analyze_project() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/symbols");
    let cases = [
        ("rust-mounted-reexports", "src/shaded/root.rs", "water"),
        ("rust-mounted-reexports", "src/bin_helper.rs", "spark"),
        ("rust-mounted-reexports", "src/twin.rs", "water"),
        ("rust-absolute-reexports/app2021", "src/seed.rs", "bud"),
        ("rust-absolute-reexports", "seed/src/lib.rs", "bud"),
        ("rust-absolute-reexports", "app2015/src/seed.rs", "bud"),
    ];
    for (fixture, file, symbol) in cases {
        let root = base.join(fixture);
        let root_str = root.display().to_string();
        let cli = parse(
            symbols_json(SymbolsArgs {
                files: vec![PathBuf::from(file)],
                root: Some(root),
                tsconfig: None,
                config: None,
                mode: SymbolsMode::SignatureImpact,
                symbol: Some(symbol.to_string()),
                kinds: Vec::new(),
                include: Include::Exports,
                format: Some(Format::Json),
                json: true,
                timings: false,
            })
            .unwrap(),
        );
        let napi = parse(
            crate::codebase::symbols_json_impl(json!({
                "root": &root_str,
                "files": [file],
                "mode": "signature-impact",
                "symbol": symbol,
            }))
            .unwrap(),
        );
        let batch = parse(
            crate::analyze_project::analyze_project_json_impl(json!({
                "root": &root_str,
                "reports": [{
                    "type": "symbols",
                    "files": [file],
                    "mode": "signature-impact",
                    "symbol": symbol,
                }],
            }))
            .unwrap(),
        );
        assert_eq!(cli, napi, "{fixture} {file}#{symbol} standalone");
        assert_eq!(
            cli, batch["reports"][0]["result"],
            "{fixture} {file}#{symbol} analyzeProject"
        );
    }
}

#[test]
fn rust_dead_exports_scope_matches_cli_napi_and_analyze_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-dead-exports-scope/fixture");
    let root_str = root.display().to_string();
    let cli_call = |file: &str, names: &[&str]| {
        dead_json(DeadExportsArgs {
            file: PathBuf::from(file),
            names: names.iter().map(|n| n.to_string()).collect(),
            root: Some(root.clone()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
    };
    let napi_call = |file: &str, names: &[&str]| {
        crate::queries::dead_exports_json_impl(json!({
            "root": &root_str,
            "file": file,
            "names": names,
        }))
    };
    let batch_call = |file: &str, names: &[&str]| {
        crate::analyze_project::analyze_project_json_impl(json!({
            "root": &root_str,
            "reports": [{ "type": "deadExports", "file": file, "names": names }],
        }))
    };
    for (file, missing) in [
        ("palette/src/documented.rs", "shad"),
        ("palette/src/plain.rs", "shad"),
        ("palette/src/private_use.rs", "Helper"),
        ("palette/src/empty_types.rs", "missing"),
    ] {
        let expected = format!("{file} exports no `{missing}`");
        let cli_err = cli_call(file, &[missing]).unwrap_err().to_string();
        let napi_err = napi_call(file, &[missing]).unwrap_err().reason;
        let batch_err = batch_call(file, &[missing]).unwrap_err().reason;
        assert_eq!(cli_err, expected, "{file} cli");
        assert_eq!(napi_err, expected, "{file} napi");
        assert!(batch_err.contains(&expected), "{file} batch: {batch_err}");
    }
    for (file, names) in [
        ("palette/src/documented.rs", &["shade"][..]),
        ("palette/src/plain.rs", &["shade"][..]),
        ("palette/src/private_use.rs", &["build"][..]),
        ("palette/src/pub_use.rs", &["Helper"][..]),
        ("palette/src/attr.rs", &["shad"][..]),
        ("palette/src/tone.rs", &["Warm"][..]),
        ("palette/src/tone.rs", &["Tone"][..]),
        ("palette/src/tone.rs", &[][..]),
        ("palette/src/paint.rs", &["apply"][..]),
        ("palette/src/paint.rs", &["Paint"][..]),
        ("palette/src/paint.rs", &[][..]),
    ] {
        let cli = parse(cli_call(file, names).unwrap());
        let napi = parse(napi_call(file, names).unwrap());
        let batch = parse(batch_call(file, names).unwrap())["reports"][0]["result"].clone();
        assert_eq!(cli, napi, "{file} {names:?} cli vs napi");
        assert_eq!(cli, batch, "{file} {names:?} cli vs batch");
    }
}
