use super::*;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;

/// Every lookup that a plan over `files` makes, asked twice for each file. The
/// last file also counts as a program that uses each of the others.
fn lookups(framework: TestFramework, files: &[&str]) -> Vec<PathBuf> {
    let mut config = NoMistakesConfig::default();
    config.tests.go.modules = vec!["shop".into(), "shop/tools".into()];
    let scope = NativeFallbackScope {
        framework,
        root: Path::new("/repo"),
        config: &config,
        all_tests: &[],
        discovered: &DiscoveredTests::default(),
        visible_paths: &[],
        allow_full_suite_fallback: false,
        unknown_users: None,
        graph: None,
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
