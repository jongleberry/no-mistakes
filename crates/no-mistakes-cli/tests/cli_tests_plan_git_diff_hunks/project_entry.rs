#[test]
fn playwright_project_entry() {
    use std::io::Write;
    use std::process::Stdio;

    let fixture = fixture_dir("project-entry");
    for case in [
        "other",
        "covered",
        "use",
        "directory",
        "server",
        "global",
        "constant",
        "setup",
        "mixed",
        "comment",
        "added",
        "renamed",
        "dynamic",
        "teardown",
        "duplicate",
        "shapes/wrapper",
        "shapes/two-arguments",
        "shapes/spread",
        "shapes/unnamed",
        "shapes/computed-name",
        "shapes/dependencies",
        "shapes/teardown",
        "shapes/dependency-spread",
        "shapes/teardown-spread",
        "shapes/importer",
    ] {
        let dir = crate::saved_fixture::materialize_path(&fixture.join("initial"));
        let root = dir.path();
        setup_git_repo(root);
        let patch = fixture.join(format!("{case}.patch"));
        // Keep the ambiguous shape identical at both endpoints. Only
        // Firefox workers change, just as in the targeted control.
        let patch = if case.starts_with("shapes/") {
            let shape = git(&["apply", patch.to_str().unwrap()], root);
            assert!(shape.status.success(), "{case}: {shape:?}");
            git_commit_all(root, "config shape");
            fixture.join("other.patch")
        } else {
            patch
        };
        let applied = git(&["apply", "-C0", patch.to_str().unwrap()], root);
        assert!(applied.status.success(), "{case}: {applied:?}");
        git_commit_all(root, case);

        let command = || {
            let mut cmd = Command::new(bin());
            cmd.args(["tests", "plan", "playwright", "--json", "--root"])
                .arg(root);
            cmd
        };
        let refs = command()
            .args(["--base", "HEAD~1", "--head", "HEAD"])
            .output()
            .unwrap();
        let diff = git(&["diff", "HEAD~1", "HEAD"], root);
        assert!(diff.status.success(), "{case}: {diff:?}");
        let mut child = command()
            .arg("--diff-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&diff.stdout).unwrap();
        let stdin = child.wait_with_output().unwrap();
        for output in [refs, stdin] {
            let plan = plan_json(&output);
            assert_eq!(
                plan["changed_files"],
                serde_json::json!(["playwright.config.ts"]),
                "{case}"
            );
            assert_eq!(
                plan["fallback_triggered"],
                !matches!(case, "other" | "comment"),
                "{case}: {plan}"
            );
            if matches!(case, "other" | "comment") {
                assert!(selected_test_names(&plan).is_empty(), "{plan}");
            } else {
                assert!(
                    plan["fallback_reason"]
                        .as_str()
                        .unwrap()
                        .contains("Selected 4 of 4"),
                    "{case}: {plan}"
                );
            }
        }
    }
}
