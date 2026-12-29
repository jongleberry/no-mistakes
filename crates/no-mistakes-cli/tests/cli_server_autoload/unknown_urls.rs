#[test]
fn unknown_autoload_warns_for_url_without_candidates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fastify-registration-runtime-outside/fixture");
    for filters in [
        vec!["/harbor/boats"],
        vec!["/harbor/boats", "src/client.ts"],
    ] {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "routes",
        ];
        args.extend(filters);
        let result = run(&args);
        assert!(result.status.success());
        assert_eq!(stdout(&result).trim(), "[]");
        assert!(String::from_utf8_lossy(&result.stderr).contains("Cannot resolve Fastify autoload"));
    }
    let result = run(&[
        "dependents",
        "backend/routes/harbor/index.ts",
        "--relationship",
        "route",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["files"], serde_json::json!([]));
    let gap = &report["diagnostics"][0];
    assert_eq!(gap["kind"], "omitted-server-route");
    assert_eq!(gap["candidates"], serde_json::json!([]));
}
