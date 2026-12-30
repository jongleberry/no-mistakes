// no-mistakes-disable-file test-correspondence: end-to-end plan cases for the resource candidates of prepared_plan/scope_files.rs under src/tests/
/// A case file that exists in the worktree but is not yet in the Git index is
/// ordinary new work, so it joins the resource inventory exactly like the
/// visible import universe: a directory read or literal read of it selects the
/// consuming test before the file is ever staged.
#[test]
fn untracked_resource_files_select_their_consuming_tests() {
    let fixture = resource_fixture_root();
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_add_all(&root);
    let output = std::process::Command::new("git")
        .current_dir(&root)
        .args([
            "rm",
            "--cached",
            "--",
            "migrations/003-added.sql",
            "resources/page.txt",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());

    for (changed, expected_test) in [
        ("migrations/003-added.sql", "directory-consumer.test.ts"),
        ("resources/page.txt", "impact-consumer.test.ts"),
    ] {
        let changed_path = no_mistakes_invocation::RepoPath::resolve_os_path(&root, changed);
        let plan = generate_plan(&resource_plan_args(&root, changed_path)).unwrap();
        assert_eq!(
            plan.selected_tests
                .iter()
                .map(|test| test.test_file.as_str())
                .collect::<Vec<_>>(),
            [expected_test],
            "{changed} is untracked yet must still reach its resource consumer"
        );
        assert_eq!(plan.selected_tests[0].reasons[0].via[0], "resource");
    }
}
