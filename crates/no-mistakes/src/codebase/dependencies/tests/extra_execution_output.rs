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
    assert_eq!(diagnostics.len(), 10);
    for name in [
        "Hidden",
        "Extended",
        "Customized",
        "Variable",
        "Painter",
        "Circular",
        "Ambiguous",
        "Generic",
        "Literal",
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

#[test]
fn an_unreadable_launch_folder_is_reported_where_it_can_matter() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/ast-snippets/ts-process-spawn/launch-forms"),
    );
    let reported = |file: &str, direction, relationship: Option<RelationshipArg>| {
        let mut args = traverse_args(root.clone(), vec![PathBuf::from(file)]);
        args.relationships = relationship.into_iter().collect();
        let output = run_json(args, direction).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        value["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| item["kind"] == "unreadable-launch-folder")
            .map(|item| {
                assert_eq!(item["file"], "folders-unreadable.mts");
                item["detail"].as_str().unwrap().to_string()
            })
            .collect::<Vec<_>>()
    };
    let process = Some(RelationshipArg::Process);

    let dependents = reported("q-unreadable.mjs", Direction::Dependents, process);
    assert_eq!(dependents.len(), 11, "{dependents:#?}");
    assert_eq!(
        dependents[0],
        "line 8 starts `q-unreadable.mjs` from a folder that cannot be read (a variable, \
         a computed value or an absolute path), so there is no process link; write the \
         folder as a literal relative path"
    );
    let all = reported("folders-unreadable.mts", Direction::Deps, None);
    assert_eq!(all.len(), 13, "{all:#?}");

    let unrelated = reported("s/moved/last.mjs", Direction::Dependents, process);
    assert_eq!(unrelated, Vec::<String>::new());
    let readable = reported("folders.mts", Direction::Deps, process);
    assert_eq!(readable, Vec::<String>::new());
    let import = Some(RelationshipArg::Import);
    let imports = reported("folders-unreadable.mts", Direction::Deps, import);
    assert_eq!(imports, Vec::<String>::new());
}

#[test]
fn an_unreadable_launch_is_reported_when_the_launched_file_is_filtered_out() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/unreadable-launch-plan"),
    );
    // `direct.test.ts` starts `launched.mjs`, which imports `lib.mjs` and is no test.
    let mut args = traverse_args(root, vec![PathBuf::from("lib.mjs")]);
    args.tests = vec!["vitest".to_string()];
    let output = run_json(args, Direction::Dependents).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert!(!output.contains("\"launched.mjs\""), "{output}");
    let reported: Vec<_> = value["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["kind"] == "unreadable-launch-folder")
        .map(|item| item["file"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(reported, ["direct.test.ts"], "{output}");
}
