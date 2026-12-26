use super::*;

#[test]
fn planning_entrypoint_diagnostics_accept_deleted_files_in_git_history() {
    let repository = crate::test_support::materialize_missing_paths_fixture();
    let root = repository.path();
    let deleted = "src/staged.ts";
    let args = crate::tests::WhyArgs {
        root: root.into(),
        framework: None,
        config: None,
        tsconfig: None,
        test: "src/new.ts".into(),
        changed: Some(deleted.into()),
        plan: None,
        format: crate::tests::WhyFormat::Json,
    };
    for committed in [false, true] {
        if committed {
            crate::test_support::git_commit_all(root, "delete source");
        }
        let warnings = crate::tests::entrypoint_diagnostics::warnings(
            root,
            &[deleted.into()],
            &[],
            crate::tests::entrypoint_diagnostics::SymbolScope::Disabled,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        crate::tests::entrypoint_diagnostics::check_live_why(root, &args).unwrap();
    }
}

#[test]
fn impact_classifies_missing_setup_helper_entrypoints_as_deleted() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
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
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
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
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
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
    let base = no_mistakes::codebase::ts_resolver::normalize_path(&fixture_rel);
    let base = base.canonicalize().unwrap_or(base);
    let config = load_v2_config(&base, None).unwrap();
    let mut impact_graph =
        crate::tests::build_test_impact_graph(base.as_path(), None, &config, None, false).unwrap();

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
        &base,
        &impact_graph,
        &[],
        &[deleted_helper],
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
        reasons: vec![ImpactReason {
            changed_file: changed_file.to_string(),
            path: vec![changed_file.to_string(), test_file.to_string()],
            via: vec!["Vitest setup fallback".to_string()],
            via_details: Vec::new(),
        }],
        targets: Vec::new(),
    };

    crate::tests::plan::merge_selected_by_test_file(
        base,
        &mut selected_map,
        &make_candidate("suite/a.test.ts", "a.ts"),
    );
    crate::tests::plan::merge_selected_by_test_file(
        base,
        &mut selected_map,
        &make_candidate(r"suite\a.test.ts", "b.ts"),
    );
    crate::tests::plan::merge_selected_by_test_file(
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
