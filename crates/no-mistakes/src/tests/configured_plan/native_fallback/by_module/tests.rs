use super::*;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;

fn computed(framework: TestFramework, files: &[&str]) -> Vec<Module> {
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
    let mut owners = Owners::default();
    let mut tests = ModuleTests::new(scope, &mut owners);
    for file in &files {
        assert!(tests.of([file].into_iter()).is_empty());
    }
    assert!(tests.of(files.iter()).is_empty());
    tests.found.into_keys().collect()
}

#[test]
fn files_and_program_folders_of_one_module_are_computed_once() {
    let files = [
        "shop/cart/cart.go",
        "shop/cart/total.go",
        "shop/cmd/server",
        "shop/tools/cmd/seed",
        "other/other.go",
    ];
    assert_eq!(
        computed(TestFramework::Go, &files),
        [
            Module::Configured(None),
            Module::Configured(Some("shop".into())),
            Module::Configured(Some("shop/tools".into())),
        ]
    );
}

#[test]
fn dotnet_and_swift_files_are_computed_one_by_one() {
    let files = ["a/A.csproj", "b/B.csproj"];
    let expected = files.map(|file| Module::File(Path::new("/repo").join(file)));
    assert_eq!(computed(TestFramework::Dotnet, &files), expected);
    assert_eq!(computed(TestFramework::Swift, &files), expected);
}
