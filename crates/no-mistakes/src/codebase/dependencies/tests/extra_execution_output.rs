#[test]
fn run_covers_lazy_import_normal_graph_filters_formats_and_timings() {
    let root = simple_root();

    let mut lazy = traverse_args(root.clone(), vec![PathBuf::from("a.mts")]);
    lazy.relationships = vec![RelationshipArg::Import];
    lazy.format = Some(Format::Md);
    lazy.timings = true;
    run(lazy, Direction::Deps).unwrap();

    let mut normal = traverse_args(root.clone(), vec![PathBuf::from("a.mts")]);
    normal.relationships = vec![RelationshipArg::All];
    normal.filters = vec!["*.mts".to_string()];
    normal.tests = vec!["vitest".to_string()];
    normal.format = Some(Format::Yml);
    run(normal, Direction::Deps).unwrap();

    let mut paths = traverse_args(root, vec![PathBuf::from("a.mts")]);
    paths.format = Some(Format::Paths);
    run(paths, Direction::Deps).unwrap();
}

#[test]
fn run_with_cwd_and_writer_surfaces_output_errors() {
    let observer = crate::diagnostics::InvocationObserver::new(false);
    let _guard = crate::diagnostics::InvocationGuard::install(observer);
    let root = simple_root();
    let args = traverse_args(root, vec![PathBuf::from("a.mts")]);
    let cwd = std::env::current_dir().unwrap();
    let mut out = FailingWriter;
    let mut timings = crate::codebase::timing::PhaseTimings::start();

    let result = collect_and_filter_entries(&args, Direction::Deps, &cwd, &mut timings).unwrap();
    let root_strs: Vec<String> = args.files.iter().map(|f| f.display().to_string()).collect();
    let err = write_output_results(Format::Json, &root_strs, &result, &mut out).unwrap_err();
    timings.mark("output");

    assert!(err.to_string().contains("synthetic write failure"));
    assert!(timings
        .phases
        .iter()
        .any(|(label, _duration)| *label == "output"));
}

#[test]
fn go_interfaces_report_partial_results() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lang-frontends/go-interfaces"),
    );
    let mut args = traverse_args(root, vec![PathBuf::from("app/contract/read.go")]);
    args.relationships = vec![RelationshipArg::Go];
    args.depth = Some(1);
    let output = run_json(args, Direction::Dependents).unwrap();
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
    let diagnostics = value["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 8);
    for name in [
        "Hidden",
        "Extended",
        "Customized",
        "Variable",
        "Painter",
        "Circular",
        "Ambiguous",
    ] {
        let diagnostic = diagnostics
            .iter()
            .find(|item| {
                item["detail"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("interface {name} at line "))
            })
            .unwrap();
        assert_eq!(diagnostic["kind"], "unanalyzable-go-source");
        assert_eq!(
            diagnostic["file"].as_str().unwrap().replace('\\', "/"),
            "app/controls/unsupported.go"
        );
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
