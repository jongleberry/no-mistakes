fn non_ts_symbols_root() -> PathBuf {
    repo_fixture(&["fixtures", "lang-frontends", "non-ts-symbols"])
}

fn non_ts_batch_reports(root: &Path, reports: Value) -> (Vec<Value>, [Option<u64>; 4]) {
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output =
        no_mistakes::diagnostics::with_observer(Some(std::sync::Arc::clone(&observer)), || {
            analyze_project_json_impl(crate::options::test_json_arg(
                json!({ "root": root, "reports": reports }).to_string(),
            ))
        })
        .unwrap();
    let results = report_results(&output);
    let work = observer.snapshot().work;
    (
        results,
        [
            work.get("lang_frontends.file_extractions").copied(),
            work.get("swift_frontends.file_extractions").copied(),
            work.get("dotnet_frontends.file_extractions").copied(),
            work.get("rust.origin_traces").copied(),
        ],
    )
}

#[test]
fn non_ts_analyze_project_matches_cli_and_standalone_napi() {
    // Nine independent requests would each start MSBuild for both projects.
    // Exercise the static project reader consistently, without changing PATH
    // for sibling tests or depending on the host SDK.
    const CHILD: &str = "NO_MISTAKES_STATIC_PARITY_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "analyze_project::domain_parity_tests::non_ts_analyze_project_matches_cli_and_standalone_napi",
            ])
            .env(CHILD, "1")
            .env("PATH", non_ts_symbols_root())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    use no_mistakes::cli::Format;
    use no_mistakes::codebase::queries::call_sites::{run_json as call_json, CallSitesArgs};
    use no_mistakes::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
    use no_mistakes::codebase::symbols::{
        run_json as symbols_json, Include, SymbolsArgs, SymbolsMode,
    };

    let root = non_ts_symbols_root();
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
        let cli_syms = parse_json(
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
        let cli_impact = parse_json(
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
        let cli_calls = parse_json(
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
        let cli_dead = parse_json(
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
        let napi_syms = parse_json(
            crate::codebase::symbols_json_impl(json!({ "root": &root_str, "files": [file] }))
                .unwrap(),
        );
        let napi_impact = parse_json(
            crate::codebase::symbols_json_impl(json!({
                "root": &root_str,
                "files": [file],
                "mode": "signature-impact",
                "symbol": live,
            }))
            .unwrap(),
        );
        let napi_calls = parse_json(
            crate::queries::call_sites_json_impl(json!({
                "root": &root_str,
                "file": file,
                "exportName": live,
            }))
            .unwrap(),
        );
        let napi_dead = parse_json(
            crate::queries::dead_exports_json_impl(json!({
                "root": &root_str,
                "file": file,
                "names": [dead, live],
            }))
            .unwrap(),
        );

        let (batch, _) = non_ts_batch_reports(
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
