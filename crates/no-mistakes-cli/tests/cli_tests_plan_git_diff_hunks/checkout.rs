fn checkout_reports(root: &std::path::Path, missing: usize) {
    let query = |args: &[&str]| {
        let output = Command::new(bin())
            .args(args)
            .arg("--root")
            .arg(root)
            .arg("--json")
            .output()
            .unwrap();
        plan_json(&output)
    };
    let plan = query(&["tests", "plan", "vitest", "--changed-file", "helper.mts"]);
    let readers = query(&["dependents", "helper.mts"]);
    for (items, kind, detail) in [
        (&plan["warnings"], "type", "message"),
        (&readers["diagnostics"], "kind", "detail"),
    ] {
        let gaps: Vec<_> = items
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item[kind] == "incomplete-checkout")
            .collect();
        assert_eq!(gaps.len(), usize::from(missing > 0), "{items}");
        if let Some(gap) = gaps.first() {
            let message = gap[detail].as_str().unwrap();
            assert!(
                message.contains(&format!("Missing tracked source files: {missing}")),
                "{gap}"
            );
            assert!(message.contains("git sparse-checkout disable"));
            assert!(message.contains("--no-skip-worktree"));
        }
    }
}

#[test]
fn partial_checkout_counts_only_absent_source_files() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("basic/initial"));
    let root = dir.path();
    setup_git_repo(root);
    checkout_reports(root, 0);
    let run = |args: &[&str]| {
        let result = git(args, root);
        assert!(result.status.success(), "{result:?}");
    };
    run(&[
        "sparse-checkout",
        "set",
        "--no-cone",
        "/*",
        "!/package.json",
    ]);
    checkout_reports(root, 0);
    run(&[
        "sparse-checkout",
        "set",
        "--no-cone",
        "/*",
        "!/package.json",
        "!/helper.test.mts",
    ]);
    checkout_reports(root, 1);
    run(&["sparse-checkout", "disable"]);
    run(&["update-index", "--skip-worktree", "helper.test.mts"]);
    checkout_reports(root, 0);
    std::fs::remove_file(root.join("helper.test.mts")).unwrap();
    checkout_reports(root, 1);
    run(&["update-index", "--no-skip-worktree", "helper.test.mts"]);
    checkout_reports(root, 0);
}

#[test]
fn partial_checkout_shallow_missing_ref_keeps_git_error() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("basic/initial"));
    let origin = dir.path();
    setup_git_repo(origin);
    let base = stdout(&git(&["rev-parse", "HEAD"], origin));
    std::fs::copy(
        fixture_dir("basic/after-helper.mts"),
        origin.join("helper.mts"),
    )
    .unwrap();
    git_commit_all(origin, "change");
    let shallow = tempfile::tempdir().unwrap();
    let clone = git(
        &[
            "clone",
            "--no-local",
            "--depth=1",
            ".",
            shallow.path().to_str().unwrap(),
        ],
        origin,
    );
    assert!(clone.status.success(), "{clone:?}");
    let raw = git(
        &["diff", &format!("{}...HEAD", base.trim())],
        shallow.path(),
    );
    assert!(!raw.status.success());
    let output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--root"])
        .arg(shallow.path())
        .args(["--base", base.trim(), "--json"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(String::from_utf8_lossy(&raw.stderr).trim()),
        "{stderr}"
    );
    assert!(stderr.contains("git-merge-base-unavailable"));
    assert!(stderr.contains("shallow clone"));
    assert!(stderr.contains("git fetch --unshallow"));
}

#[test]
fn partial_checkout_respects_project_and_directory_scope() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("partial"));
    let root = dir.path();
    setup_git_repo(root);
    assert!(
        git(&["sparse-checkout", "set", "--cone", "app", "other"], root)
            .status
            .success()
    );
    checkout_reports(root, 0);
    assert!(git(&["sparse-checkout", "set", "--cone", "other"], root)
        .status
        .success());
    checkout_reports(root, 1);
    for (pattern, missing) in [("other/**", false), ("app/", true), ("**/*.mts", true)] {
        let output = Command::new(bin())
            .args(["dependents", "--root"])
            .arg(root)
            .args(["helper.mts", "--depth", "1", "--filter", pattern, "--json"])
            .output()
            .unwrap();
        let report = plan_json(&output);
        assert_eq!(
            report.to_string().contains("incomplete-checkout"),
            missing,
            "{report}"
        );
    }
    assert!(git(&["sparse-checkout", "set", "--cone", "app"], root)
        .status
        .success());
    let output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args(["--changed-file", "helper.mts", "--json"])
        .output()
        .unwrap();
    let plan = plan_json(&output);
    assert!(!plan.to_string().contains("incomplete-checkout"), "{plan}");
}

fn sparse_readers(root: &std::path::Path, file: &str, args: &[&str], count: usize) {
    let output = Command::new(bin())
        .arg("dependents")
        .arg(file)
        .args(["--depth", "1", "--root"])
        .arg(root)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let report = plan_json(&output);
    let gaps: Vec<_> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "incomplete-checkout")
        .collect();
    assert_eq!(gaps.len(), usize::from(count > 0), "{args:?} {report}");
    if let Some(gap) = gaps.first() {
        assert!(
            gap["detail"]
                .as_str()
                .unwrap()
                .contains(&format!("Missing tracked source files: {count} ")),
            "{report}"
        );
    }
}

#[test]
fn partial_checkout_direct_test_reader_with_another_test_present() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("readers"));
    let root = dir.path();
    setup_git_repo(root);
    let vitest = ["--test", "vitest"];
    sparse_readers(root, "helper.mts", &vitest, 0);
    assert!(git(&["sparse-checkout", "set", "--cone", "present"], root)
        .status
        .success());
    assert!(root.join("present/other.test.mts").exists());
    assert!(!root.join("missing/reader.test.mts").exists());
    sparse_readers(root, "helper.mts", &vitest, 1);
    sparse_readers(root, "helper.mts", &["--test", "playwright"], 0);
    sparse_readers(
        root,
        "helper.mts",
        &["--test", "vitest", "--filter", "missing/other.mts"],
        2,
    );
    assert!(git(&["mv", "custom.mts", "vitest.config.mts"], root)
        .status
        .success());
    sparse_readers(root, "helper.mts", &vitest, 1);
    sparse_readers(
        root,
        "helper.mts",
        &["--test", "vitest", "--filter", "missing/other.mts"],
        1,
    );
}

#[test]
fn partial_checkout_asset_importers_respect_relationships() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("readers"));
    let root = dir.path();
    setup_git_repo(root);
    assert!(git(&["sparse-checkout", "set", "--cone", "present"], root)
        .status
        .success());
    for file in ["data.json", "style.css"] {
        sparse_readers(root, file, &[], 2);
        sparse_readers(
            root,
            file,
            &["--relationship", "asset", "--test", "vitest"],
            1,
        );
    }
    sparse_readers(root, "helper.mts", &["--relationship", "asset"], 0);
}

#[test]
fn sparse_hidden_workspace_and_route_imports() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("hidden-readers"));
    let root = dir.path();
    setup_git_repo(root);
    assert!(git(
        &[
            "sparse-checkout",
            "set",
            "--no-cone",
            "/*",
            "!/consumer/arithmetic.mts"
        ],
        root
    )
    .status
    .success());
    for relationship in ["workspace", "route-import"] {
        sparse_readers(root, "lib/index.mts", &["--relationship", relationship], 1);
    }
}

#[test]
fn sparse_hidden_runner_config_can_select_a_custom_test_name() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("hidden-readers"));
    let root = dir.path();
    setup_git_repo(root);
    let vitest = ["--test", "vitest"];
    sparse_readers(root, "lib/index.mts", &vitest, 0);
    assert!(git(
        &[
            "sparse-checkout",
            "set",
            "--no-cone",
            "/*",
            "!/consumer/arithmetic.mts",
            "!/vitest.config.mts"
        ],
        root
    )
    .status
    .success());
    // Only the config is identifiable without its include patterns.
    sparse_readers(root, "lib/index.mts", &vitest, 1);
    sparse_readers(root, "lib/index.mts", &["--test", "playwright"], 0);
}

#[test]
fn sparse_package_readers_warn_in_queries_and_plans() {
    let dir = crate::saved_fixture::materialize_path(&fixture_dir("sparse-languages"));
    let root = dir.path();
    setup_git_repo(root);
    let query = |args: &[&str]| {
        plan_json(
            &Command::new(bin())
                .args(args)
                .arg("--root")
                .arg(root)
                .arg("--json")
                .output()
                .unwrap(),
        )
    };
    for sparse in [false, true] {
        if sparse {
            assert!(git(&["sparse-checkout", "set", "src"], root)
                .status
                .success());
        }
        for (runner, file, reader) in [
            ("python", "basket.py", "tests/test_basket.py"),
            ("cargo", "src/lib.rs", "tests/count.rs"),
        ] {
            let readers = query(&["dependents", file]);
            let plan = query(&[
                "tests",
                "plan",
                runner,
                "--changed-file",
                file,
                "--full-suite-threshold",
                "off",
            ]);
            let impact = query(&["impacted-checks", file]);
            assert_eq!(
                selected_test_names(&plan).iter().any(|name| name == reader),
                !sparse,
                "{plan}"
            );
            assert_eq!(plan["inventory"]["skipped_files"], usize::from(sparse));
            for (report, field, key) in [
                (&readers, "diagnostics", "kind"),
                (&plan, "warnings", "type"),
                (&impact, "warnings", "type"),
            ] {
                let count = report[field]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|item| item[key] == "incomplete-checkout")
                    .count();
                assert_eq!(count, usize::from(sparse), "{report}");
            }
        }
    }
}
