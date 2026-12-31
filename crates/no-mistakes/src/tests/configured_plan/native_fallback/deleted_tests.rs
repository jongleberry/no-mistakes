use super::*;
use no_mistakes::codebase::test_discovery::TestExecutionTarget;

fn discovered_with_test(test: &Path, config: &str) -> DiscoveredTests {
    DiscoveredTests {
        tests: vec![test.to_path_buf()],
        targets_by_path: BTreeMap::from([(
            test.to_path_buf(),
            vec![TestExecutionTarget {
                cwd: None,
                runner: "php".to_string(),
                config: Some(config.to_string()),
                workspace: false,
                project: None,
                base_command: vec!["phpunit".to_string()],
                runner_args: vec![relative_path(Path::new("/repo"), test)],
            }],
        )]),
        ..Default::default()
    }
}

#[test]
fn deleted_helper_warns_and_triggers_package_fallback() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = vec!["bakery".to_string()];
    let test = root.join("bakery/tests/Unit/LoafTest.php");
    let all_tests = vec![test.clone()];
    let discovered = discovered_with_test(&test, "bakery");
    let deleted = vec![root.join("bakery/tests/Support/LoafFactory.php")];

    let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let result = native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope: NativeFallbackScope {
            framework: TestFramework::Php,
            root,
            config: &config,
            all_tests: &all_tests,
            discovered: &discovered,
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            go_module_boundaries: None,
            revisions: None,
            diff_files: &[],
            links: None,
        },
        changed_files: &[],
        deleted_files: &deleted,
        selected_map: &BTreeMap::new(),
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &HashSet::new(),
    });

    assert!(result.fallback.is_some());
    assert_eq!(result.fallback.unwrap().1.len(), 1);
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].r#type, "untraced-deleted-file");
    assert_eq!(
        result.warnings[0].file,
        "bakery/tests/Support/LoafFactory.php"
    );
}

#[test]
fn deleted_helper_warns_when_all_tests_is_empty() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.dart.packages = vec!["empty".to_string()];
    let deleted = vec![root.join("empty/test/support/empty_factory.dart")];

    let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let result = native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope: NativeFallbackScope {
            framework: TestFramework::Dart,
            root,
            config: &config,
            all_tests: &[],
            discovered: &DiscoveredTests::default(),
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            go_module_boundaries: None,
            revisions: None,
            diff_files: &[],
            links: None,
        },
        changed_files: &[],
        deleted_files: &deleted,
        selected_map: &BTreeMap::new(),
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &HashSet::new(),
    });

    assert!(result.fallback.is_none());
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].r#type, "untraced-deleted-file");
    assert_eq!(
        result.warnings[0].file,
        "empty/test/support/empty_factory.dart"
    );
}

#[test]
fn deleted_helper_warns_when_owning_package_has_no_tests() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = vec!["bakery".to_string(), "empty".to_string()];
    let test = root.join("bakery/tests/Unit/LoafTest.php");
    let all_tests = vec![test.clone()];
    let discovered = discovered_with_test(&test, "bakery");
    let deleted = vec![root.join("empty/tests/Support/EmptyFactory.php")];

    let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let result = native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope: NativeFallbackScope {
            framework: TestFramework::Php,
            root,
            config: &config,
            all_tests: &all_tests,
            discovered: &discovered,
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            go_module_boundaries: None,
            revisions: None,
            diff_files: &[],
            links: None,
        },
        changed_files: &[],
        deleted_files: &deleted,
        selected_map: &BTreeMap::new(),
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &HashSet::new(),
    });

    assert!(result.fallback.is_none());
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].r#type, "untraced-deleted-file");
    assert_eq!(
        result.warnings[0].file,
        "empty/tests/Support/EmptyFactory.php"
    );
}

#[test]
fn deleted_test_file_emits_no_fallback_or_warning() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = vec!["bakery".to_string()];
    let test = root.join("bakery/tests/Unit/LoafTest.php");
    let all_tests = vec![test.clone()];
    let discovered = discovered_with_test(&test, "bakery");
    let deleted = vec![root.join("bakery/tests/Unit/GoneTest.php")];

    let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let result = native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope: NativeFallbackScope {
            framework: TestFramework::Php,
            root,
            config: &config,
            all_tests: &all_tests,
            discovered: &discovered,
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            go_module_boundaries: None,
            revisions: None,
            diff_files: &[],
            links: None,
        },
        changed_files: &[],
        deleted_files: &deleted,
        selected_map: &BTreeMap::new(),
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &HashSet::new(),
    });

    assert!(result.fallback.is_none());
    assert!(result.warnings.is_empty());
}

#[test]
fn only_untraced_deleted_file_warning_belongs_on_stderr() {
    let native = Warning {
        r#type: UNTRACED_DELETED_FILE_WARNING.to_string(),
        message: "File `src/helper.rs` was deleted; cargo users of it could not be determined."
            .to_string(),
        file: "src/helper.rs".to_string(),
        line: None,
    };
    let generic = Warning {
        r#type: "deleted-file".to_string(),
        message: "File `src/helper.ts` was deleted.".to_string(),
        file: "src/helper.ts".to_string(),
        line: None,
    };
    assert!(native.belongs_on_stderr());
    assert!(!generic.belongs_on_stderr());
}

#[test]
fn edited_php_helper_self_reason_still_triggers_package_fallback() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = vec!["bakery".to_string()];
    let helper = root.join("bakery/tests/Support/LoafFactory.php");
    let test = root.join("bakery/tests/Unit/LoafTest.php");
    let all_tests = vec![helper.clone(), test.clone()];
    let discovered = discovered_with_test(&test, "bakery");
    let reason = |changed_file: &str, via: &str| {
        crate::tests::ImpactReason::new(
            changed_file.to_string(),
            vec![changed_file.to_string()],
            vec![via.to_string()],
            Vec::new(),
        )
    };
    let selected = |path: &Path, r| {
        BTreeMap::from([(
            path.to_path_buf(),
            SelectedTest {
                test_file: relative_path(root, path),
                kind: None,
                native_scope: Default::default(),
                confidence: crate::tests::Confidence::High,
                reasons: vec![r],
                targets: Vec::new(),
            },
        )])
    };
    let run = |changed: &PathBuf, map: &BTreeMap<PathBuf, SelectedTest>| {
        let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
            no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
        ));
        native_fallback_selection(NativeFallbackSelectionInputs {
            warning_files: Default::default(),
            scope: NativeFallbackScope {
                framework: TestFramework::Php,
                root,
                config: &config,
                all_tests: &all_tests,
                discovered: &discovered,
                dotnet_facts: None,
                allow_full_suite_fallback: false,
                unknown_users: None,
                graph: None,
                sources: &test_store,
                go_module_boundaries: None,
                revisions: None,
                diff_files: &[],
                links: None,
            },
            changed_files: std::slice::from_ref(changed),
            deleted_files: &[],
            selected_map: map,
            extra_traced_changed_files: &HashSet::new(),
            owners: &mut Default::default(),
            used: &HashSet::new(),
        })
    };

    let helper_self = run(
        &helper,
        &selected(
            &helper,
            reason("bakery/tests/Support/LoafFactory.php", "self"),
        ),
    );
    assert!(helper_self.fallback.is_some());
    assert!(helper_self.warnings.is_empty());

    let test_self = run(
        &test,
        &selected(&test, reason("bakery/tests/Unit/LoafTest.php", "self")),
    );
    assert!(test_self.fallback.is_none());

    let helper_dep = run(
        &helper,
        &selected(
            &test,
            reason("bakery/tests/Support/LoafFactory.php", "dependency"),
        ),
    );
    assert!(helper_dep.fallback.is_none());
}
