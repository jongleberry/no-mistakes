use super::{assert_traced, fixture, paths, plan, run, selected, DEFAULT};

#[test]
fn imports_run_parent_initializers() {
    let root = fixture("issue-9922");
    let changed = "shop/registry.py";
    assert_traced(
        &root,
        DEFAULT,
        changed,
        &["tests/test_calc.py", "tests/test_registry.py"],
    );
    for importer in ["tests/test_calc.py", "shop/relative.py"] {
        assert_eq!(
            paths(&root, DEFAULT, "dependencies", importer),
            [
                "shop/__init__.py",
                "shop/pricing/__init__.py",
                "shop/pricing/calc.py",
                changed
            ]
        );
    }
    assert!(paths(&root, DEFAULT, "dependents", changed).contains(&"tests/test_calc.py".to_owned()));
}

#[test]
fn pytest_collects_tests_through_all_parent_packages() {
    for (case, changed) in [
        ("plugins", "shop/registry.py"),
        ("options", "shop/registry.py"),
        ("toml-options", "shop/registry.py"),
        ("src-plugins", "src/shop/registry.py"),
    ] {
        let root = fixture("issue-9922").with_file_name(case);
        let result = plan(&root, DEFAULT, changed, &[]);
        assert!(
            selected(&result).contains(&"tests/test_smoke.py"),
            "{case}: {result}"
        );
    }
    for case in ["collection", "conftest"] {
        let root = fixture("issue-9922").with_file_name(case);
        let result = plan(&root, DEFAULT, "shop/registry.py", &[]);
        assert!(
            selected(&result).contains(&"shop/tests/test_smoke.py"),
            "{case}: {result}"
        );
        if case == "collection" {
            assert!(
                selected(&result).contains(&"unrelated/test_unrelated.py"),
                "{result}"
            );
        }
    }
}

#[test]
fn a_namespace_directory_still_loads_its_regular_parent() {
    let root = fixture("issue-9922").with_file_name("namespace");
    assert_traced(
        &root,
        DEFAULT,
        "shop/registry.py",
        &[
            "tests/test_calc.py",
            "tests/test_data.py",
            "tests/test_namespace.py",
        ],
    );
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", "tests/test_namespace.py"),
        ["shop/__init__.py", "shop/registry.py"]
    );
}

#[test]
fn python_initializers_preserve_explicit_test_subjects() {
    let root = fixture("issue-9922").with_file_name("subjects");
    let check = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(check.status.success(), "{check:?}");
    let root = root.with_file_name("nested");
    for importer in ["shop/pricing/consumer.py", "shop/pricing/star.py"] {
        let files = paths(&root, DEFAULT, "dependencies", importer);
        for expected in [
            "shop/__init__.py",
            "shop/pricing/__init__.py",
            "shop/registry.py",
        ] {
            assert!(
                files.iter().any(|file| file == expected),
                "{importer}: {files:?}"
            );
        }
    }
}

#[test]
fn pytest_plugins_use_the_last_assignment_and_later_additions() {
    let root = fixture("issue-9922").with_file_name("plugins");
    let deps = paths(&root, DEFAULT, "dependencies", "conftest.py");
    assert!(deps.contains(&"shop/plugin.py".to_owned()), "{deps:?}");
    assert!(deps.contains(&"shop/extra.py".to_owned()), "{deps:?}");
    assert!(!deps.contains(&"shop/old.py".to_owned()), "{deps:?}");
}
