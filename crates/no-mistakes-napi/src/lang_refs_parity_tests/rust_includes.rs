use super::parse;
use no_mistakes::cli::Format;
use no_mistakes::codebase::symbols::{run_json as symbols_json, Include, SymbolsArgs, SymbolsMode};
use serde_json::json;
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("../../fixtures/symbols/{name}"),
    )
}

fn run_cli(root: &Path, file: &str, symbol: &str) -> anyhow::Result<String> {
    symbols_json(SymbolsArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root.to_owned()),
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
}

#[test]
fn rust_build_script_include_signature_impact_matches_cli_and_napi() {
    let build_root = fixture_root("rust-include-build");
    let plain_root = fixture_root("rust-include-plain");
    let expr_root = fixture_root("rust-include-build-expr");

    let build_cli = parse(run_cli(&build_root, "src/seed.rs", "trace_seed").unwrap());
    let plain_cli = parse(run_cli(&plain_root, "src/seed.rs", "trace_seed").unwrap());
    assert_eq!(build_cli, plain_cli);

    let build_str = build_root.display().to_string();
    let build_napi = parse(
        crate::codebase::symbols_json_impl(json!({
            "root": &build_str,
            "files": ["src/seed.rs"],
            "mode": "signature-impact",
            "symbol": "trace_seed",
        }))
        .unwrap(),
    );
    let build_batch = parse(
        crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": &build_str,
                "reports": [{
                    "type": "symbols",
                    "files": ["src/seed.rs"],
                    "mode": "signature-impact",
                    "symbol": "trace_seed",
                }],
            })
            .to_string(),
        ))
        .unwrap(),
    );
    assert_eq!(build_cli, build_napi);
    assert_eq!(build_cli, build_batch["reports"][0]["result"]);

    let expr_cli_err = run_cli(&expr_root, "src/lib.rs", "seed")
        .unwrap_err()
        .to_string();
    let expr_str = expr_root.display().to_string();
    let expr_napi_err = crate::codebase::symbols_json_impl(json!({
        "root": &expr_str,
        "files": ["src/lib.rs"],
        "mode": "signature-impact",
        "symbol": "seed",
    }))
    .unwrap_err()
    .reason;
    let expr_batch_err =
        crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": &expr_str,
                "reports": [{
                    "type": "symbols",
                    "files": ["src/lib.rs"],
                    "mode": "signature-impact",
                    "symbol": "seed",
                }],
            })
            .to_string(),
        ))
        .unwrap_err()
        .reason;
    for err in [&expr_cli_err, &expr_napi_err, &expr_batch_err] {
        assert!(
            err.contains("could not parse Rust build script file"),
            "{err}"
        );
    }
}

fn inc_report(name: &str) -> serde_json::Value {
    let root = fixture_root(name);
    let cli = parse(run_cli(&root, "src/lib.rs", "seed").unwrap());
    let options = json!({
        "root": root, "files": ["src/lib.rs"], "mode": "signature-impact", "symbol": "seed"
    });
    let native = parse(crate::codebase::symbols_json_impl(options).unwrap());
    let batch = parse(crate::analyze_project::analyze_project_json_impl(
        crate::options::test_json_arg(json!({
            "root": root, "reports": [{
                "type": "symbols", "files": ["src/lib.rs"], "mode": "signature-impact", "symbol": "seed"
            }]
        }).to_string())
    ).unwrap());
    assert_eq!(cli, native);
    assert_eq!(cli, batch["reports"][0]["result"]);
    cli
}

#[test]
fn non_rs_include_finds_the_caller_with_and_without_a_build_script() {
    let build = inc_report("rust-include-inc-build");
    let plain = inc_report("rust-include-inc-plain");
    assert_eq!(build, plain);
    assert_eq!(
        plain["productionCallers"],
        json!([{
            "file": "src/caller.inc", "depth": 1, "via": ["rust-use"]
        }])
    );
    assert_eq!(plain["warnings"].as_array().unwrap().len(), 1);
    assert_eq!(plain["warnings"][0]["type"], "no-suggested-tests");
}

#[test]
fn unavailable_non_rs_includes_warn_about_missing_callers() {
    let report = inc_report("rust-include-inc-gaps");
    let warnings = report["warnings"].as_array().unwrap();
    for (file, reason) in [
        ("invalid.inc", "read"),
        ("src/absent.inc", "outside"),
        ("src/expression.inc", "parse"),
    ] {
        assert!(
            warnings.iter().any(|warning| {
                let message = warning["message"].as_str().unwrap();
                warning["type"] == "unread-include"
                    && message.contains(file)
                    && message.contains(reason)
                    && message.contains("Callers and tests can be missing")
            }),
            "{report}"
        );
    }
}
