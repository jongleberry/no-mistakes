use super::*;

pub(super) fn swift_manifest_fallback_tests(
    root: &Path,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<PathBuf> {
    let rel = slash_path(&relative_path(root, trigger_file));
    if !rel.ends_with("Package.swift") {
        return Vec::new();
    }
    let package = if rel == "Package.swift" {
        ""
    } else {
        let Some(package) = rel.strip_suffix("/Package.swift") else {
            return Vec::new();
        };
        package
    };
    tests_with_strict_target_configs(all_tests, discovered, [package.to_string()])
}

pub(super) fn dotnet_fallback_tests(
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    visible_paths: &[PathBuf],
) -> dotnet::ScopedTests {
    let rel = relative_path(root, trigger_file);
    if rel.ends_with(".csproj") {
        return dotnet::project_fallback_tests(
            root,
            config,
            trigger_file,
            all_tests,
            discovered,
            visible_paths,
        );
    }
    if rel.ends_with(".sln") {
        return dotnet::solution_fallback_tests(root, trigger_file, all_tests, discovered);
    }
    dotnet::ScopedTests::default()
}

pub(super) fn tests_with_target_configs<I>(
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
    tests_with_target_config_set(all_tests, discovered, &configs)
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

pub(super) fn tests_with_nonempty_target_configs<I>(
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
    tests_with_target_config_set(all_tests, discovered, &configs)
}

fn tests_with_target_config_set(
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    configs: &BTreeSet<String>,
) -> Vec<PathBuf> {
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
                            .is_none_or(|config| configs.contains(&normalize_config_path(config)))
                    })
                })
        })
        .cloned()
        .collect()
}
