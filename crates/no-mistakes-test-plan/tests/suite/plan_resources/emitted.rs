// no-mistakes-disable-file test-correspondence: end-to-end plan cases for the emitted module URLs of prepared_plan/closure_edges_paths.rs under src/tests/
/// One stray `tsc` run leaves `resize.worker.js` beside `resize.worker.ts`. The URL
/// names the `.js` file, and a change to its source must still select the test,
/// whether or not Git tracks the `.js` file.
#[test]
fn a_module_url_reaches_the_emitted_file_and_its_source() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/module-url-beside-source",
        ),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_add_all(&root);

    let assert_selected = |state: &str| {
        for config in [".no-mistakes.yml", ".no-mistakes.project.yml"] {
            for changed in [
                "workers/resize.worker.js",
                "workers/resize.worker.ts",
                "workers/pixels.ts",
            ] {
                let in_root =
                    |path| no_mistakes_invocation::RepoPath::resolve_os_path(&root, path);
                let mut args = resource_plan_args(&root, in_root(changed));
                args.config = Some(in_root(config));
                let plan = detailed_plan(&args).unwrap();
                let tests = plan.selected_tests.iter().map(|test| test.test_file.as_str());
                assert_eq!(
                    tests.collect::<Vec<_>>(),
                    ["app/app.test.ts"],
                    "{changed} with {config}, .js {state}"
                );
            }
        }
    };
    assert_selected("tracked");
    let output = std::process::Command::new("git")
        .current_dir(&root)
        .args(["rm", "--cached", "--", "workers/resize.worker.js"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_selected("untracked");
}

#[test]
fn literal_import_meta_resolve_selects_only_relative_consumers() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/import-meta-resolve",
        ),
    );
    let changed = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "cli.mts");
    let mut args = resource_plan_args(&root, changed);
    args.framework = Some(TestFramework::Vitest);
    let plan = detailed_plan(&args).unwrap();
    let selected = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str());
    assert_eq!(
        selected.collect::<Vec<_>>(),
        [
            "base.test.mts",
            "command.test.mts",
            "direct.test.mts",
            "indirect.test.mts",
            "url.test.mts"
        ]
    );
    assert!(!plan.fallback_triggered);
}

#[test]
fn directory_relative_node_launches_select_only_script_consumers() {
        let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/node-directory",
        ),
    );
    for framework in [
        TestFramework::Vitest,
        TestFramework::Jest,
        TestFramework::Bun,
        TestFramework::Playwright,
    ] {
        let in_root = |path| no_mistakes_invocation::RepoPath::resolve_os_path(&root, path);
        let mut args = resource_plan_args(&root, in_root("cli.mts"));
        args.framework = Some(framework);
        let plan = generate_plan(&args).unwrap();
        let selected = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str());
        assert_eq!(
            selected.collect::<Vec<_>>(),
            ["amber.test.ts", "launch.test.ts"]
        );
        assert!(plan.unaccounted_changed_files.is_empty());
        assert!(plan.warnings.is_empty());
        assert!(!plan.fallback_triggered);

        args.changed_file = vec![in_root("other.mts")];
        let control = generate_plan(&args).unwrap();
        assert!(control.selected_tests.is_empty());
        assert_eq!(control.unaccounted_changed_files, ["other.mts"]);
        assert!(control.warnings.is_empty());
        assert!(!control.fallback_triggered);
    }
}
