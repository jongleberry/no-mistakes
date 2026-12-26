use super::{
    dotnet, dotnet_fallback_tests, slash_path, swift_manifest_fallback_tests, NativeFallbackScope,
    NoMistakesConfig, Path, PathBuf, TestFramework,
};

pub(super) fn native_fallback_tests(
    scope: NativeFallbackScope<'_>,
    trigger_file: &Path,
    owners: &mut super::super::dotnet_owners::Owners,
) -> Vec<PathBuf> {
    let NativeFallbackScope {
        framework,
        root,
        config,
        all_tests,
        discovered,
        visible_paths,
        allow_full_suite_fallback,
        ..
    } = scope;
    let scoped = match framework {
        TestFramework::Swift => {
            swift_manifest_fallback_tests(root, trigger_file, all_tests, discovered)
        }
        TestFramework::Dotnet => {
            let fallback = dotnet_fallback_tests(
                root,
                config,
                trigger_file,
                all_tests,
                discovered,
                visible_paths,
            );
            if !fallback.files.is_empty() {
                owners.projects.extend(fallback.projects);
            }
            fallback.files
        }
        TestFramework::Python
        | TestFramework::Go
        | TestFramework::Cargo
        | TestFramework::Rails
        | TestFramework::Php
        | TestFramework::Java
        | TestFramework::Kotlin
        | TestFramework::Elixir
        | TestFramework::Dart => super::super::native_fallback_lang::language_fallback_tests(
            framework,
            root,
            config,
            trigger_file,
            all_tests,
            discovered,
        ),
        TestFramework::Playwright
        | TestFramework::Vitest
        | TestFramework::Jest
        | TestFramework::Bun
        | TestFramework::Node => Vec::new(),
    };
    if scoped.is_empty() && allow_full_suite_fallback {
        owners.full_suite = true;
        all_tests.to_vec()
    } else {
        scoped
    }
}

pub(super) fn is_native_source_or_project_change(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
) -> bool {
    let rel = slash_path(rel);
    match framework {
        TestFramework::Dotnet => {
            rel.ends_with(".csproj")
                || dotnet::is_configured_solution(root, config, &rel)
                || is_dotnet_global_configuration(&rel)
                || (rel.ends_with(".cs") && !dotnet::is_test_path(&rel))
        }
        TestFramework::Swift => {
            rel.rsplit('/')
                .next()
                .is_some_and(no_mistakes::codebase::swift::is_swift_manifest_name)
                || no_mistakes::codebase::swift::is_xcode_manifest_path(Path::new(&rel))
                || (rel.ends_with(".swift")
                    && !rel
                        .split('/')
                        .any(|part| part.eq_ignore_ascii_case("tests")))
        }
        TestFramework::Python
        | TestFramework::Go
        | TestFramework::Cargo
        | TestFramework::Rails
        | TestFramework::Php
        | TestFramework::Java
        | TestFramework::Kotlin
        | TestFramework::Elixir
        | TestFramework::Dart => super::super::native_fallback_lang::is_language_native_change(
            framework, root, config, &rel,
        ),
        TestFramework::Playwright
        | TestFramework::Vitest
        | TestFramework::Jest
        | TestFramework::Bun
        | TestFramework::Node => false,
    }
}

fn is_dotnet_global_configuration(rel: &str) -> bool {
    matches!(
        rel.rsplit('/').next(),
        Some("Directory.Build.props" | "Directory.Build.targets" | "NuGet.config" | "global.json")
    )
}

pub(super) fn untraced_native_changes(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    selected_map: &std::collections::BTreeMap<PathBuf, super::SelectedTest>,
    extra_traced_changed_files: &std::collections::HashSet<String>,
) -> Vec<PathBuf> {
    if !super::super::native_fallback_lang::is_native_framework(framework) {
        return Vec::new();
    }
    let mut traced: std::collections::HashSet<String> = selected_map
        .values()
        .flat_map(|test| test.reasons.iter().map(|r| slash_path(&r.changed_file)))
        .collect();
    traced.extend(extra_traced_changed_files.iter().cloned());
    let mut triggers = std::collections::BTreeSet::new();
    for changed in changed_files.iter().chain(deleted_files.iter()) {
        let rel = slash_path(&super::relative_path(root, changed));
        if is_native_source_or_project_change(framework, root, config, &rel)
            && !traced.contains(&rel)
        {
            triggers.insert(changed.clone());
        }
    }
    triggers.into_iter().collect()
}

pub(super) fn untraced_deleted_warnings(
    framework: TestFramework,
    root: &Path,
    untraced: &[PathBuf],
    deleted_files: &[PathBuf],
) -> Vec<crate::tests::Warning> {
    if deleted_files.is_empty() {
        return Vec::new();
    }
    let deleted: std::collections::HashSet<&Path> =
        deleted_files.iter().map(PathBuf::as_path).collect();
    let name = super::framework_name(framework);
    untraced
        .iter()
        .filter(|path| deleted.contains(path.as_path()))
        .map(|path| {
            let file = super::relative_path(root, path);
            crate::tests::Warning {
                r#type: "deleted-file".to_string(),
                message: format!(
                    "File `{file}` was deleted; {name} users of it could not be determined."
                ),
                file,
                line: None,
            }
        })
        .collect()
}
