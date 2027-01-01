#[test]
fn playwright_project_entry() {
    use std::io::Write;
    use std::process::Stdio;

    let fixture = fixture_dir("project-entry");
    for case in [
        "shapes/getter",
        "shapes/setter",
        "shapes/method",
        "shapes/computed",
        "shapes/root-spread",
        "devices/literal",
        "devices/alias",
        "devices/dynamic",
        "devices/call",
        "devices/other",
        "devices/getter",
        "devices/foreign",
        "shapes/partial",
        "shapes/mutable-export",
        "call",
        "call-removed",
        "assignment",
        "update",
        "constructor",
        "delete",
        "directory-new",
        "directory-new-removed",
        "shapes/local",
        "shapes/foreign",
        "shapes/alias",
        "shapes/consumer-dependencies",
        "shapes/consumer-teardown",
        "api",
        "removed",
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
        if case == "api" {
            let base = fixture.join("api-base.patch");
            assert!(git(&["apply", base.to_str().unwrap()], root)
                .status
                .success());
            git_commit_all(root, "unlisted project spec");
        }
        let patch = if case.ends_with("-removed") {
            assert!(git(&["apply", "-R", patch.to_str().unwrap()], root)
                .status
                .success());
            git_commit_all(root, "old entry");
            patch
        } else if case.starts_with("shapes/") || case.starts_with("devices/") {
            let shape = git(&["apply", patch.to_str().unwrap()], root);
            assert!(shape.status.success(), "{case}: {shape:?}");
            git_commit_all(root, "config shape");
            fixture.join(if case.starts_with("devices/") {
                "workers.patch"
            } else {
                "other.patch"
            })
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
            let targeted = matches!(
                case,
                "other" | "comment" | "shapes/alias" | "devices/literal" | "devices/alias"
            );
            assert_eq!(plan["fallback_triggered"], !targeted, "{case}: {plan}");
            if targeted {
                assert!(selected_test_names(&plan).is_empty(), "{plan}");
            } else {
                assert!(
                    plan["fallback_reason"]
                        .as_str()
                        .unwrap()
                        .contains(if case == "api" {
                            "Selected 5 of 5"
                        } else {
                            "Selected 4 of 4"
                        }),
                    "{case}: {plan}"
                );
            }
        }
    }
}
