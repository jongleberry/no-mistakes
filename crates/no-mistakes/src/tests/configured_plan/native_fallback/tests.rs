use super::*;
use crate::tests::{Confidence, ImpactReason};
use std::slice::from_ref;

fn swift_test_target(
    config: Option<String>,
    project: &str,
) -> no_mistakes::codebase::test_discovery::TestExecutionTarget {
    no_mistakes::codebase::test_discovery::TestExecutionTarget {
        cwd: None,
        runner: "swift".to_string(),
        config,
        workspace: false,
        project: Some(project.to_string()),
        base_command: vec!["swift".to_string(), "test".to_string()],
        runner_args: Vec::new(),
    }
}

#[test]
fn unscoped_native_full_suite_fallback_requires_explicit_opt_in() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/native-fallback-opt-in"),
    );
    let test = root.join("Tests/App.Tests/ServiceTests.cs");
    let all_tests = vec![test.clone()];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        ..Default::default()
    };
    let changed = vec![root.join("src/App.cs")];

    let test_store = no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let select = |allow_full_suite_fallback| {
        native_fallback_selection(NativeFallbackSelectionInputs {
            warning_files: Default::default(),
            scope: NativeFallbackScope {
                framework: TestFramework::Dotnet,
                root: &root,
                config: &NoMistakesConfig::default(),
                all_tests: &all_tests,
                discovered: &discovered,
                dotnet_facts: None,
                allow_full_suite_fallback,
                unknown_users: None,
                graph: None,
                sources: &test_store,
                revisions: None,
                links: None,
            },
            changed_files: &changed,
            deleted_files: &[],
            selected_map: &BTreeMap::new(),
            extra_traced_changed_files: &HashSet::new(),
            owners: &mut Default::default(),
            used: &HashSet::new(),
        })
        .fallback
    };
    assert!(select(false).is_none());
    let (_, enabled) =
        select(true).expect("explicit opt-in should permit the full-suite native fallback");
    assert_eq!(enabled.len(), 1);
    assert_eq!(enabled[0].test_file, "Tests/App.Tests/ServiceTests.cs");
}

#[test]
fn dotnet_project_fallback_reuses_prepared_facts() {
    let body = include_str!("dotnet.rs");
    assert!(body.contains("dotnet_facts"));
    assert!(!body.contains("collect_dotnet_facts"));
    assert!(!body.contains("discover_files("));
    assert!(!body.contains("discover_visible_paths("));
}

#[test]
fn native_source_detection_handles_backslash_paths() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config
        .tests
        .dotnet
        .solutions
        .push("dotnet-clients/App.sln".to_string());
    config.tests.rust.packages.push("crates/tool".to_string());
    assert!(is_native_source_or_project_change(
        TestFramework::Swift,
        root,
        &config,
        r"swift-clients\core\Sources\App\Config.swift",
        &test_store()
    ));
    assert!(!is_native_source_or_project_change(
        TestFramework::Swift,
        root,
        &config,
        r"swift-clients\core\Tests\AppTests\ConfigTests.swift",
        &test_store()
    ));
    assert!(!is_native_source_or_project_change(
        TestFramework::Swift,
        root,
        &config,
        r"swift-clients\core\tests\AppTests\ConfigTests.swift",
        &test_store()
    ));
    assert!(is_native_source_or_project_change(
        TestFramework::Cargo,
        root,
        &config,
        r"crates\tool\src\lib.rs",
        &test_store()
    ));
    assert!(is_native_source_or_project_change(
        TestFramework::Cargo,
        root,
        &config,
        r"crates\tool\Cargo.toml",
        &test_store()
    ));
    assert!(!is_native_source_or_project_change(
        TestFramework::Cargo,
        root,
        &config,
        r"crates\tool\tests\plan.rs",
        &test_store()
    ));
    assert!(is_native_source_or_project_change(
        TestFramework::Dotnet,
        root,
        &config,
        r"dotnet-clients\App.sln",
        &test_store()
    ));
    assert!(is_native_source_or_project_change(
        TestFramework::Dotnet,
        root,
        &config,
        r"dotnet-clients\src\App\AppConfig.cs",
        &test_store()
    ));
    assert!(!is_native_source_or_project_change(
        TestFramework::Dotnet,
        root,
        &config,
        r"dotnet-clients\tests\App.Tests\AppConfigTests.cs",
        &test_store()
    ));
}

#[test]
fn native_changes_include_deleted_paths() {
    let root = Path::new("/repo");
    let config = NoMistakesConfig::default();
    let changed = PathBuf::from("/repo/src/App/App.csproj");
    let deleted = PathBuf::from("/repo/src/Other/Other.csproj");
    let test_store = test_store();
    let triggers = untraced_native_changes(
        NativeFallbackScope {
            framework: TestFramework::Dotnet,
            root,
            config: &config,
            all_tests: &[],
            discovered: &DiscoveredTests::default(),
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            revisions: None,
            links: None,
        },
        [from_ref(&changed), from_ref(&deleted)],
        &BTreeMap::new(),
        &HashSet::new(),
    );
    assert!(triggers.keys().eq([&changed, &deleted]));
}

#[test]
fn native_fallback_does_not_trigger_when_every_candidate_is_already_used() {
    let root = Path::new("/repo");
    let test = root.join("Tests/RootTests/APIClientTests.swift");
    let all_tests = vec![test.clone()];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        targets_by_path: BTreeMap::from([(
            test.clone(),
            vec![swift_test_target(Some(String::new()), "RootTests")],
        )]),
        ..Default::default()
    };
    let mut selected_map = BTreeMap::new();
    selected_map.insert(
        test.clone(),
        SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: relative_path(root, &test),
            confidence: Confidence::High,
            reasons: vec![ImpactReason::new(
                relative_path(root, &root.join("Package.swift")),
                vec!["Package.swift".to_string(), relative_path(root, &test)],
                vec!["direct".to_string()],
                Vec::new(),
            )],
            targets: Vec::new(),
        },
    );
    let used = HashSet::from([relative_path(root, &test)]);
    let test_store = test_store();
    assert!(native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope: NativeFallbackScope {
            framework: TestFramework::Swift,
            root,
            config: &NoMistakesConfig::default(),
            all_tests: &all_tests,
            discovered: &discovered,
            dotnet_facts: None,
            allow_full_suite_fallback: false,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            revisions: None,
            links: None,
        },
        changed_files: &[root.join("Package.swift")],
        deleted_files: &[],
        selected_map: &selected_map,
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &used,
    })
    .fallback
    .is_none());
}

#[test]
fn root_swift_manifest_scopes_to_root_package_tests() {
    let root = Path::new("/repo");
    let root_test = root.join("Tests/RootTests/APIClientTests.swift");
    let client_test = root.join("clients/Tests/ClientTests/APIClientTests.swift");
    let unconfigured_test = root.join("other/Tests/OtherTests.swift");
    let all_tests = vec![
        root_test.clone(),
        client_test.clone(),
        unconfigured_test.clone(),
    ];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        targets_by_path: BTreeMap::from([
            (
                root_test.clone(),
                vec![swift_test_target(Some(".".to_string()), "RootTests")],
            ),
            (
                client_test,
                vec![swift_test_target(
                    Some("clients".to_string()),
                    "ClientTests",
                )],
            ),
            (
                unconfigured_test,
                vec![swift_test_target(None, "OtherTests")],
            ),
        ]),
        ..Default::default()
    };

    assert_eq!(
        swift_manifest_fallback_tests(root, &root.join("Package.swift"), &all_tests, &discovered),
        vec![root_test]
    );
}

#[test]
fn dotnet_project_test_flag_marks_explicit_test_projects() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.dotnet.projects.insert(
        "manual-tests".to_string(),
        no_mistakes::config::v2::schema::DotnetProjectConfig {
            project: "tests/Manual/Manual.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: true,
        },
    );
    let project_path = PathBuf::from("/repo/tests/Manual/Manual.csproj");
    let explicit = explicit_dotnet_test_projects(root, &config);
    let facts = no_mistakes::codebase::dotnet::DotnetProjectFacts {
        project_path,
        is_test: false,
        ..Default::default()
    };

    assert!(dotnet_project_is_test(&facts, &explicit));
}

#[test]
fn target_config_matching_normalizes_dot_prefixes() {
    let root = Path::new("/repo");
    let test = root.join("clients/tests/App.Tests/AppServiceTests.cs");
    let all_tests = vec![test.clone()];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        targets_by_path: BTreeMap::from([(
            test.clone(),
            vec![no_mistakes::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "dotnet".to_string(),
                config: Some("./clients/tests/App.Tests/App.Tests.csproj".to_string()),
                workspace: false,
                project: Some("Company.App.Tests".to_string()),
                base_command: vec!["dotnet".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            }],
        )]),
        ..Default::default()
    };

    assert_eq!(
        tests_with_target_configs(
            root,
            &all_tests,
            &discovered,
            ["clients/tests/App.Tests/App.Tests.csproj".to_string()]
        )
        .files,
        vec![test]
    );
}

#[test]
fn scoped_fallback_preserves_unscoped_discovered_tests() {
    let root = Path::new("/repo");
    let scoped = root.join("clients/tests/App.Tests/AppServiceTests.cs");
    let unscoped = root.join("fallback/UnknownTests.cs");
    let all_tests = vec![scoped.clone(), unscoped.clone()];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        targets_by_path: BTreeMap::from([
            (
                scoped.clone(),
                vec![no_mistakes::codebase::test_discovery::TestExecutionTarget {
                    cwd: None,
                    runner: "dotnet".to_string(),
                    config: Some("clients/tests/App.Tests/App.Tests.csproj".to_string()),
                    workspace: false,
                    project: Some("Company.App.Tests".to_string()),
                    base_command: vec!["dotnet".to_string(), "test".to_string()],
                    runner_args: Vec::new(),
                }],
            ),
            (
                unscoped.clone(),
                vec![no_mistakes::codebase::test_discovery::TestExecutionTarget {
                    cwd: None,
                    runner: "dotnet".to_string(),
                    config: None,
                    workspace: false,
                    project: None,
                    base_command: vec!["dotnet".to_string(), "test".to_string()],
                    runner_args: Vec::new(),
                }],
            ),
        ]),
        ..Default::default()
    };

    assert_eq!(
        tests_with_target_configs(
            root,
            &all_tests,
            &discovered,
            ["clients/tests/App.Tests/App.Tests.csproj".to_string()]
        )
        .files,
        vec![scoped, unscoped]
    );
}

#[test]
fn empty_scoped_configs_do_not_select_unscoped_tests() {
    let root = Path::new("/repo");
    let unscoped = root.join("fallback/UnknownTests.cs");
    let all_tests = vec![unscoped.clone()];
    let discovered = DiscoveredTests {
        tests: all_tests.clone(),
        targets_by_path: BTreeMap::from([(
            unscoped,
            vec![no_mistakes::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "dotnet".to_string(),
                config: None,
                workspace: false,
                project: None,
                base_command: vec!["dotnet".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            }],
        )]),
        ..Default::default()
    };

    assert!(
        tests_with_target_configs(root, &all_tests, &discovered, Vec::<String>::new())
            .files
            .is_empty()
    );
}

#[test]
fn framework_name_includes_jest() {
    assert_eq!(framework_name(TestFramework::Jest), "jest");
}

#[test]
fn parse_solution_projects_normalizes_backslash_parent_segments_on_absolute_entries() {
    let base = Path::new("/repo");
    let source = concat!(
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = ",
        "\"App.Tests\", \"/repo/solutions\\..\\tests\\App.Tests.csproj\", \"{11111111-1111-1111-1111-111111111111}\"\n",
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = ",
        "\"Relative.Tests\", \"solutions\\..\\tests\\Relative.Tests.csproj\", \"{22222222-2222-2222-2222-222222222222}\"\n",
    );
    assert_eq!(
        dotnet::parse_solution_projects(base, base, source),
        vec![
            "tests/App.Tests.csproj".to_string(),
            "tests/Relative.Tests.csproj".to_string(),
        ]
    );
}

#[test]
fn project_fallback_tests_selects_referencing_test_project() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture_rel = manifest_dir
        .join("..")
        .join("..")
        .join("fixtures")
        .join("config")
        .join("full-suite-projects-without-top-level")
        .join("dotnet");
    let base = no_mistakes::codebase::ts_resolver::normalize_path(&fixture_rel);
    let mut config = NoMistakesConfig::default();
    config.tests.dotnet.projects.insert(
        "app-tests".to_string(),
        no_mistakes::config::v2::schema::DotnetProjectConfig {
            project: "tests/App.Tests/App.Tests.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: true,
        },
    );
    let app_proj = base.join("src").join("App").join("App.csproj");
    let test_proj = base.join("tests/App.Tests/App.Tests.csproj");
    let test_file = base.join("tests/App.Tests/AppTests.cs");
    let visible = vec![app_proj.clone(), test_proj, test_file.clone()];
    let discovered = DiscoveredTests {
        tests: vec![test_file.clone()],
        targets_by_path: BTreeMap::from([(
            test_file.clone(),
            vec![no_mistakes::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "dotnet".to_string(),
                config: Some("tests/App.Tests/App.Tests.csproj".to_string()),
                workspace: false,
                project: Some("App.Tests".to_string()),
                base_command: vec!["dotnet".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            }],
        )]),
        ..Default::default()
    };

    let projects = no_mistakes::codebase::dotnet::configured_projects(&base, &config.tests.dotnet);
    let facts = no_mistakes::codebase::dotnet::collect_dotnet_facts_with_sources(
        &base, &visible, &projects, None,
    );
    let all_tests = std::slice::from_ref(&test_file);
    assert_eq!(
        dotnet::project_fallback_tests(
            &base,
            &config,
            &app_proj,
            all_tests,
            &discovered,
            Some(&facts)
        )
        .files,
        all_tests
    );
    assert!(dotnet::project_fallback_tests(
        &base,
        &NoMistakesConfig::default(),
        &app_proj,
        all_tests,
        &discovered,
        None,
    )
    .files
    .is_empty());
    assert!(dotnet::project_fallback_tests(
        &base,
        &config,
        &base.join("unrelated.csproj"),
        all_tests,
        &discovered,
        Some(&facts),
    )
    .files
    .is_empty());
}

fn test_store() -> no_mistakes::codebase::ts_source::SourceStore {
    no_mistakes::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ))
}
