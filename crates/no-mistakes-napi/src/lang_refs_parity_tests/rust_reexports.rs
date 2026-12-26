use super::parse;
use no_mistakes::cli::Format;
use no_mistakes::codebase::symbols::{run_json as symbols_json, Include, SymbolsArgs, SymbolsMode};
use serde_json::json;
use std::path::{Path, PathBuf};

#[test]
fn rust_reexport_signature_impact_matches_cli_napi_and_analyze_project() {
    let base = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols",
    );
    let cases = [
        ("rust-mounted-reexports", "src/shaded/root.rs", "water"),
        ("rust-mounted-reexports", "src/bin_helper.rs", "spark"),
        ("rust-mounted-reexports", "src/twin.rs", "water"),
        ("rust-absolute-reexports/app2021", "src/seed.rs", "bud"),
        ("rust-absolute-reexports", "seed/src/lib.rs", "bud"),
        ("rust-absolute-reexports", "app2015/src/seed.rs", "bud"),
        ("rust-macro-module-reexports", "src/mac_sys.rs", "open"),
        (
            "rust-macro-module-reexports",
            "src/mac_facade/hidden.rs",
            "probe",
        ),
        ("rust-macro-module-reexports", "src/plain.rs", "extra"),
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
