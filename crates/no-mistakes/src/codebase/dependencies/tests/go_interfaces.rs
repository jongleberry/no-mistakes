#[test]
fn go_interfaces_report_partial_results() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lang-frontends/go-interfaces"),
    );
    let output = run_json(
        TraverseArgs {
            files: vec![PathBuf::from("app/contract/read.go")],
            file_symbols: Vec::new(),
            file_entrypoints_are_structured: Vec::new(),
            root: Some(root),
            tsconfig: None,
            depth: Some(1),
            filters: Vec::new(),
            target_modules: Vec::new(),
            tests: Vec::new(),
            format: Some(Format::Json),
            json: true,
            relationships: vec![RelationshipArg::Go],
            include_symbols: false,
            candidate_include: Vec::new(),
            candidate_exclude: Vec::new(),
            projection: TraverseProjection::Graph,
            timings: false,
        },
        Direction::Dependents,
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    let files = value["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for file in files {
        assert!(file["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "go-implements"));
    }
    assert_eq!(value["diagnostics"][0]["kind"], "unanalyzable-go-source");
    assert_eq!(
        value["diagnostics"][0]["file"]
            .as_str()
            .unwrap()
            .replace('\\', "/"),
        "app/controls/broken.go"
    );
}
