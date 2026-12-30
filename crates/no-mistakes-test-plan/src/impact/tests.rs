use super::*;

#[test]
fn planning_entrypoint_diagnostics_accept_deleted_files_in_git_history() {
    let repository = no_mistakes_core::test_support::materialize_missing_paths_fixture();
    let root = repository.path();
    let deleted = "src/staged.ts";
    let args = no_mistakes_core::tests::WhyArgs {
        root: root.into(),
        framework: None,
        config: None,
        tsconfig: None,
        test: "src/new.ts".into(),
        changed: Some(deleted.into()),
        plan: None,
        format: no_mistakes_core::tests::WhyFormat::Json,
    };
    for committed in [false, true] {
        if committed {
            no_mistakes_core::test_support::git_commit_all(root, "delete source");
        }
        let warnings = no_mistakes_core::tests::entrypoint_diagnostics::warnings(
            root,
            &[deleted.into()],
            &[],
            no_mistakes_core::tests::entrypoint_diagnostics::SymbolScope::Disabled,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        no_mistakes_core::tests::entrypoint_diagnostics::check_live_why(root, &args).unwrap();
    }
}

#[test]
fn impact_classifies_missing_setup_helper_entrypoints_as_deleted() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-setup-dependencies"),
    );
    let plan = generate_impact_plan(&ImpactArgs {
        entrypoints: vec!["runtime-owner/setup/deleted-runtime-helper.ts".to_string()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root,
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();

    assert!(plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        plan.selected_tests[0].test_file,
        "runtime-owner/runtime-owner.test.ts"
    );
    assert!(plan.fallback_reason.as_deref().is_some_and(|reason| {
        reason.contains("transitive dependency of a resolved setup was deleted")
    }));
}

#[test]
fn impact_keeps_native_tests_when_optional_vitest_discovery_fails() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/impact-invalid-vitest-config"),
    );
    let plan = generate_impact_plan(&ImpactArgs {
        entrypoints: vec!["tests/ServiceTests.cs".to_string()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root,
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();

    assert_eq!(plan.selected_tests[0].test_file, "tests/ServiceTests.cs");
    assert_eq!(plan.selected_tests[0].reasons[0].via, ["self"]);
}

#[test]
fn impact_rejects_valid_vitest_discovery_errors() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/impact-invalid-vitest-discovery"),
    );
    let result = generate_impact_plan(&ImpactArgs {
        entrypoints: vec!["tests/ServiceTests.cs".to_string()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root,
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    });

    assert!(result.is_err());
}

#[test]
fn impact_finish_preserves_backslash_test_names_under_vitest_fallback() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture_rel = manifest_dir
        .join("..")
        .join("..")
        .join("fixtures")
        .join("test-plan")
        .join("vitest-setup-dependencies");
    let base = no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture_rel);
    let base = base.canonicalize().unwrap_or(base);
    let (config, mut impact_graph) =
        no_mistakes_core::tests::build_test_impact_graph(base.as_path(), None, None, false)
            .unwrap();

    let owner_test = base.join("runtime-owner").join("runtime-owner.test.ts");
    let targets = impact_graph
        .vitest_discovered
        .targets_by_path
        .get(&owner_test)
        .expect("runtime-owner targets")
        .clone();
    let slash_test = base.join("runtime-owner").join("suite").join("a.test.ts");
    let backslash_test = base.join("runtime-owner").join(r"suite\a.test.ts");
    for extra in [&slash_test, &backslash_test] {
        if !impact_graph.vitest_discovered.tests.contains(extra) {
            impact_graph.vitest_discovered.tests.push(extra.clone());
        }
        impact_graph
            .vitest_discovered
            .targets_by_path
            .insert(extra.clone(), targets.clone());
    }

    let deleted_helper = base
        .join("runtime-owner")
        .join("setup")
        .join("deleted-runtime-helper.ts");
    let plan = super::finish::finish(
        (&base, &config),
        &impact_graph,
        &super::finish::Inputs {
            deleted_files: vec![deleted_helper],
            ..Default::default()
        },
        HashMap::new(),
        Vec::new(),
        HashSet::new(),
    );
    let files: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    if Path::new(r"suite\a.test.ts").components().count() == 1 {
        assert_eq!(
            files,
            [
                "runtime-owner/runtime-owner.test.ts",
                "runtime-owner/suite/a.test.ts",
                r"runtime-owner/suite\a.test.ts",
            ]
        );
    } else {
        assert_eq!(
            files,
            [
                "runtime-owner/runtime-owner.test.ts",
                "runtime-owner/suite/a.test.ts",
            ]
        );
    }
}

#[test]
fn merge_selected_by_test_file_merges_duplicate_and_preserves_backslash_key() {
    let base = Path::new("/repo");
    let mut selected_map = HashMap::new();
    let make_candidate = |test_file: &str, changed_file: &str| SelectedTest {
        kind: None,
        native_scope: Default::default(),
        test_file: test_file.to_string(),
        confidence: Confidence::High,
        reasons: vec![ImpactReason::new(
            changed_file.to_string(),
            vec![changed_file.to_string(), test_file.to_string()],
            vec!["Vitest setup fallback".to_string()],
            Vec::new(),
        )],
        targets: Vec::new(),
    };

    no_mistakes_core::tests::plan::merge_selected_by_test_file(
        base,
        &mut selected_map,
        &make_candidate("suite/a.test.ts", "a.ts"),
    );
    no_mistakes_core::tests::plan::merge_selected_by_test_file(
        base,
        &mut selected_map,
        &make_candidate(r"suite\a.test.ts", "b.ts"),
    );
    no_mistakes_core::tests::plan::merge_selected_by_test_file(
        base,
        &mut selected_map,
        &make_candidate("suite/a.test.ts", "c.ts"),
    );

    if Path::new(r"suite\a.test.ts").components().count() == 1 {
        assert_eq!(selected_map.len(), 2);
        let slash_key = base.join("suite").join("a.test.ts");
        let backslash_key = base.join(r"suite\a.test.ts");
        assert_eq!(selected_map[&slash_key].test_file, "suite/a.test.ts");
        assert_eq!(selected_map[&slash_key].reasons.len(), 2);
        assert_eq!(selected_map[&backslash_key].test_file, r"suite\a.test.ts");
        assert_eq!(selected_map[&backslash_key].reasons.len(), 1);
    } else {
        assert_eq!(selected_map.len(), 1);
        let slash_key = base.join("suite").join("a.test.ts");
        assert_eq!(selected_map[&slash_key].test_file, "suite/a.test.ts");
        assert_eq!(selected_map[&slash_key].reasons.len(), 3);
    }
}

fn cargo_impact(fixture: &str, changed: &str) -> TestPlan {
    generate_impact_plan(&ImpactArgs {
        root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture),
        entrypoints: vec![changed.into()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap()
}

#[test]
fn cargo_impact_keeps_runnable_tests_and_reports_manifest_fallback() {
    let suite = [
        "fern/benches/frond.rs",
        "fern/examples/sprig.rs",
        "fern/src/lib.rs",
        "fern/tests/sprout.rs",
    ];
    for (changed, expected) in [
        ("fern/data/growth.txt", &suite[3..]),
        ("fern/tests/common/mod.rs", &suite[3..]),
        ("moss/src/lib.rs", &suite[3..]),
        ("fern/src/leaf.rs", &suite[..]),
        ("fern/Cargo.toml", &suite[..]),
        ("fern/examples/sprig.rs", &suite[1..2]),
        ("fern/benches/frond.rs", &suite[..1]),
    ] {
        let plan = cargo_impact("cargo-impact", changed);
        for file in expected {
            assert!(
                plan.selected_tests
                    .iter()
                    .any(|test| test.test_file == *file
                        && test.targets.iter().any(|target| target.runner == "cargo")),
                "{changed} must select {file}: {plan:?}"
            );
        }
        assert!(
            plan.selected_tests.iter().all(|test| !matches!(
                test.test_file.as_str(),
                "fern/tests/common/mod.rs" | "opal/src/lib.rs"
            )),
            "{changed}: {plan:?}"
        );
        assert_eq!(
            plan.fallback_triggered,
            changed == "fern/Cargo.toml",
            "{changed}: {plan:?}"
        );
        if plan.fallback_triggered {
            assert!(plan
                .fallback_reason
                .as_deref()
                .unwrap()
                .contains("fern/Cargo.toml"));
        }
    }
}

#[test]
fn cargo_impact_tracks_a_literal_read_independently_of_the_fixture_contents() {
    let plan = cargo_impact("cargo-impact-clean", "fern/data/growth.txt");
    // Ordinary Rust package edges may reach other runnable targets. The
    // fixture reader must still have a direct resource explanation.
    let test = plan
        .selected_tests
        .iter()
        .find(|test| test.test_file == "fern/tests/sprout.rs")
        .expect("literal fixture reader");
    assert!(test
        .reasons
        .iter()
        .any(|reason| reason.path == ["fern/data/growth.txt", "fern/tests/sprout.rs"]));
    assert!(!plan.fallback_triggered);
}

#[test]
fn cargo_impact_leaves_mixed_workspace_typescript_queries_scoped() {
    for entry in ["web/frost.ts", "web/frost.ts#frost"] {
        let plan = generate_impact_plan(&ImpactArgs {
            root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/test-plan/cargo-impact-clean"),
            entrypoints: vec![entry.into()],
            entrypoint_symbols: Vec::new(),
            include_symbols: entry.contains('#'),
            config: None,
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap();
        assert!(!plan.fallback_triggered, "{entry}: {plan:?}");
        assert_eq!(plan.selected_tests.len(), 1, "{entry}: {plan:?}");
        assert_eq!(plan.selected_tests[0].test_file, "web/frost.test.ts");
    }
}

#[test]
fn cargo_impact_reports_untraced_computed_fixtures() {
    for fixture in ["cargo-computed", "cargo-computed-clean"] {
        let plan = cargo_impact(fixture, "fern/fixtures/input.json");
        assert!(plan.fallback_triggered, "{plan:?}");
        assert!(
            plan.fallback_reason
                .as_deref()
                .is_some_and(|reason| reason.contains("fern/fixtures/input.json")),
            "{plan:?}"
        );
        assert_eq!(plan.selected_tests.len(), 1, "{plan:?}");
        assert_eq!(plan.selected_tests[0].test_file, "fern/tests/read.rs");
    }
}

#[test]
fn cargo_impact_follows_uncertain_unlisted_dependencies_only_to_listed_users() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/reader-scope");
    let impact = |config| {
        generate_impact_plan(&ImpactArgs {
            root: root.clone(),
            entrypoints: vec!["tool/src/lib.rs".into()],
            entrypoint_symbols: Vec::new(),
            include_symbols: false,
            config,
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap()
    };
    let plan = impact(Some(root.join("dependent.yml")));
    assert!(plan.fallback_triggered, "{plan:?}");
    assert!(
        plan.fallback_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("tool/src/lib.rs")),
        "{plan:?}"
    );
    assert_eq!(plan.selected_tests.len(), 1, "{plan:?}");
    assert_eq!(plan.selected_tests[0].test_file, "client/tests/a.rs");
    let unrelated = impact(None);
    assert!(!unrelated.fallback_triggered, "{unrelated:?}");
    assert!(unrelated.selected_tests.is_empty(), "{unrelated:?}");
}
