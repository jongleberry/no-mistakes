use super::*;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;

/// Every lookup that a plan over `files` makes, asked twice for each file. The
/// last file also counts as a program that uses each of the others.
fn lookups(framework: TestFramework, files: &[&str]) -> Vec<PathBuf> {
    let mut config = NoMistakesConfig::default();
    config.tests.go.modules = vec!["shop".into(), "shop/tools".into()];
    let test_store = no_mistakes_core::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes_core::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let scope = NativeFallbackScope {
        framework,
        root: Path::new("/repo"),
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
    };
    let files: Vec<_> = files
        .iter()
        .map(|file| Path::new("/repo").join(file))
        .collect();
    let programs = BTreeSet::from([files.last().unwrap().clone()]);
    let mut calls = Vec::new();
    let mut tests = ModuleTests::new(scope, |file: &Path| {
        calls.push(file.to_path_buf());
        Vec::new()
    });
    for file in files.iter().chain(&files) {
        assert!(tests.of(file, &programs).is_empty());
    }
    assert!(!tests.full_suite);
    calls
}

#[test]
fn a_module_is_looked_up_once_for_all_its_files_and_programs() {
    let files = [
        "shop/cart/cart.go",
        "shop/cart/total.go",
        "shop/tools/seed.go",
        "other/other.go",
        "shop/cmd/server",
    ];
    // Three modules: `shop`, `shop/tools` and none.
    assert_eq!(
        lookups(TestFramework::Go, &files),
        ["shop/cart/cart.go", "shop/tools/seed.go", "other/other.go"]
            .map(|file| Path::new("/repo").join(file))
    );
}

#[test]
fn dotnet_and_swift_files_are_looked_up_one_by_one() {
    let files = ["a/A.csproj", "a/B.csproj"];
    for framework in [TestFramework::Dotnet, TestFramework::Swift] {
        let mut calls = lookups(framework, &files);
        calls.sort();
        assert_eq!(calls, files.map(|file| Path::new("/repo").join(file)));
    }
}

#[test]
fn untested_extra_triggers_full_suite_for_python_but_not_go() {
    let root = Path::new("/repo");
    let app_test = root.join("app/test_app.py");
    let billing_test = root.join("billing/test_billing.py");
    let all_tests = vec![app_test.clone(), billing_test];
    let changed = root.join("app/db.py");
    let extra = BTreeSet::from([root.join("shared/plugin.py")]);

    let run = |framework: TestFramework| {
        let test_store =
            no_mistakes_core::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
                no_mistakes_core::codebase::ts_source::FileInventory::from_paths(&[]),
            ));
        let mut config = NoMistakesConfig::default();
        if framework == TestFramework::Go {
            config.tests.go.modules = vec!["app".into(), "shared".into(), "billing".into()];
        } else {
            config.tests.python.packages = vec!["app".into(), "shared".into(), "billing".into()];
        }
        let scope = NativeFallbackScope {
            framework,
            root,
            config: &config,
            all_tests: &all_tests,
            discovered: &DiscoveredTests::default(),
            dotnet_facts: None,
            allow_full_suite_fallback: true,
            unknown_users: None,
            graph: None,
            sources: &test_store,
            go_module_boundaries: None,
            revisions: None,
            diff_files: &[],
            links: None,
        };
        let mut tests = ModuleTests::new(scope, |file: &Path| {
            if file.starts_with(root.join("app")) {
                vec![app_test.clone()]
            } else {
                Vec::new()
            }
        });
        let selected = tests.of(&changed, &extra).into_owned();
        (selected, tests.full_suite)
    };

    let (py_selected, py_full) = run(TestFramework::Python);
    assert!(py_full);
    assert_eq!(py_selected, all_tests);

    let (go_selected, go_full) = run(TestFramework::Go);
    assert!(!go_full);
    assert_eq!(go_selected, vec![app_test]);
}

#[test]
fn unowned_linked_targets_cache_by_alias_owners() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["services/api".into(), "services/web".into()];
    let mut links = no_mistakes_core::fx::fx_map();
    let link_a = root.join("services/api/shared");
    let link_b = root.join("services/web/shared");
    let target_a = root.join("shared_a");
    let target_b = root.join("shared_b");
    links.insert(link_a.clone(), target_a.clone());
    links.insert(link_b.clone(), target_b.clone());
    let mut directory_links = no_mistakes_core::fx::PathSet::default();
    directory_links.insert(link_a);
    directory_links.insert(link_b);
    let linked_inputs = no_mistakes_core::codebase::dependencies::graph::LinkedInputs {
        root: root.to_path_buf(),
        links,
        directory_links,
        skip: Vec::new(),
    };
    let api_test = root.join("services/api/test_api.py");
    let web_test = root.join("services/web/test_web.py");
    let test_store = no_mistakes_core::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes_core::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let scope = NativeFallbackScope {
        framework: TestFramework::Python,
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
        links: Some(&linked_inputs),
    };
    let mut tests = ModuleTests::new(scope, |file: &Path| {
        if file.starts_with(&target_a) {
            vec![api_test.clone()]
        } else if file.starts_with(&target_b) {
            vec![web_test.clone()]
        } else {
            Vec::new()
        }
    });
    let empty = BTreeSet::new();
    // An unowned, unlinked file sorting first must not poison linked targets.
    assert!(tests.of(&root.join("aaa_unowned.py"), &empty).is_empty());
    assert_eq!(
        tests.of(&target_a.join("a.py"), &empty).as_ref(),
        std::slice::from_ref(&api_test)
    );
    assert_eq!(
        tests.of(&target_b.join("b.py"), &empty).as_ref(),
        std::slice::from_ref(&web_test)
    );
}
