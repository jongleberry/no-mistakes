use super::{
    dotnet, normalize_config_path, relative_path, slash_path, BTreeSet, DiscoveredTests,
    NoMistakesConfig, Path, PathBuf,
};

pub fn swift_manifest_fallback_tests(
    root: &Path,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<PathBuf> {
    let rel = slash_path(&relative_path(root, trigger_file));
    let package = match rel.rsplit_once('/') {
        Some((dir, name)) if no_mistakes_core::codebase::swift::is_swift_manifest_name(name) => dir,
        Some((dir, "project.pbxproj")) if dir.ends_with(".xcodeproj") => dir,
        Some((dir, "contents.xcworkspacedata")) if dir.ends_with(".xcworkspace") => dir,
        None if no_mistakes_core::codebase::swift::is_swift_manifest_name(&rel) => "",
        _ => return Vec::new(),
    };
    tests_with_strict_target_configs(all_tests, discovered, [package.to_string()])
}

pub fn dotnet_fallback_tests(
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    dotnet_facts: Option<&no_mistakes_core::codebase::dotnet::DotnetFactMap>,
) -> dotnet::ScopedTests {
    let rel = relative_path(root, trigger_file);
    if rel.ends_with(".csproj") {
        return dotnet::project_fallback_tests(
            root,
            config,
            trigger_file,
            all_tests,
            discovered,
            dotnet_facts,
        );
    }
    if no_mistakes_core::codebase::dotnet::is_solution_path(&rel) {
        return dotnet::solution_fallback_tests(root, trigger_file, all_tests, discovered);
    }
    dotnet::ScopedTests::default()
}

fn tests_with_strict_target_configs<I>(
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    configs: I,
) -> Vec<PathBuf>
where
    I: IntoIterator<Item = String>,
{
    let configs: BTreeSet<String> = configs
        .into_iter()
        .map(|config| normalize_config_path(&config))
        .collect();
    if configs.is_empty() {
        return Vec::new();
    }
    all_tests
        .iter()
        .filter(|test| {
            discovered
                .targets_by_path
                .get(*test)
                .is_some_and(|targets| {
                    targets.iter().any(|target| {
                        target
                            .config
                            .as_ref()
                            .is_some_and(|config| configs.contains(&normalize_config_path(config)))
                    })
                })
        })
        .cloned()
        .collect()
}

pub fn tests_with_target_configs(
    root: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    configs: impl IntoIterator<Item = String>,
) -> dotnet::ScopedTests {
    use no_mistakes_core::codebase::dotnet::resolve_msbuild_path;
    let projects: BTreeSet<_> = configs
        .into_iter()
        .map(|config| resolve_msbuild_path(root, &config))
        .collect();
    if projects.is_empty() {
        return dotnet::ScopedTests::default();
    }
    let files = all_tests
        .iter()
        .filter(|test| {
            discovered
                .targets_by_path
                .get(*test)
                .is_some_and(|targets| {
                    targets.iter().any(|target| {
                        target.config.as_ref().is_none_or(|config| {
                            projects.contains(&resolve_msbuild_path(root, config))
                        })
                    })
                })
        })
        .cloned()
        .collect();
    dotnet::ScopedTests { files, projects }
}
