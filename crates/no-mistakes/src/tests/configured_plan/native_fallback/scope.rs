use super::{
    dotnet, dotnet_fallback_tests, slash_path, swift_manifest_fallback_tests, NativeFallbackScope,
    NoMistakesConfig, Path, PathBuf, TestFramework,
};

pub(super) fn scoped_tests(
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
        dotnet_facts,
        ..
    } = scope;
    match framework {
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
                dotnet_facts,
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
    }
}

pub(super) fn is_native_source_or_project_change(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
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
            framework, root, config, &rel, sources,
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
    scope: NativeFallbackScope<'_>,
    changed_and_deleted: [&[PathBuf]; 2],
    selected_map: &std::collections::BTreeMap<PathBuf, super::SelectedTest>,
    extra_traced_changed_files: &std::collections::HashSet<String>,
) -> std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<PathBuf>> {
    let NativeFallbackScope {
        framework,
        root,
        config,
        discovered,
        unknown_users,
        sources,
        ..
    } = scope;
    if !super::super::native_fallback_lang::is_native_framework(framework) {
        return std::collections::BTreeMap::new();
    }
    let mut traced: std::collections::HashSet<String> = selected_map
        .values()
        .flat_map(|test| {
            test.reasons.iter().filter_map(|r| {
                let changed = slash_path(&r.changed_file);
                let php_helper_self = framework == TestFramework::Php
                    && r.via == ["self"]
                    && !changed.ends_with("Test.php");
                (!php_helper_self).then_some(changed)
            })
        })
        .collect();
    traced.extend(extra_traced_changed_files.iter().cloned());
    let supplemental_only = super::unknown_users::supplemental_only(scope);
    let mut triggers = std::collections::BTreeMap::new();
    let [modified, deleted] = changed_and_deleted;
    let modified = modified.iter().map(|p| (p, false));
    for (changed, removed) in modified.chain(deleted.iter().map(|p| (p, true))) {
        let rel = slash_path(&super::relative_path(root, changed));
        // A deleted test helper is no longer present in discovery's support set.
        let removed_cs = removed && framework == TestFramework::Dotnet && rel.ends_with(".cs");
        if !removed_cs
            && !discovered.support.contains(changed)
            && !is_native_source_or_project_change(framework, root, config, &rel, sources)
        {
            continue;
        }
        let unknown =
            unknown_users.map_or_else(std::collections::BTreeSet::new, |u| u.reached_by(changed));
        if !unknown.is_empty() || !traced.contains(&rel) || supplemental_only(changed) {
            triggers.insert(changed.clone(), unknown);
        }
    }
    triggers
}

pub(in crate::tests) const UNTRACED_DELETED_FILE_WARNING: &str = "untraced-deleted-file";

pub(in super::super) fn untraced_deleted_file_warning(
    framework: TestFramework,
    root: &Path,
    path: &Path,
) -> crate::tests::Warning {
    let name = super::framework_name(framework);
    let file = super::relative_path(root, path);
    crate::tests::Warning {
        r#type: UNTRACED_DELETED_FILE_WARNING.to_string(),
        message: format!("File `{file}` was deleted; {name} users of it could not be determined."),
        file,
        line: None,
    }
}

pub(super) fn untraced_deleted_warnings(
    framework: TestFramework,
    root: &Path,
    untraced: &std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<PathBuf>>,
    deleted_files: &[PathBuf],
) -> Vec<crate::tests::Warning> {
    if deleted_files.is_empty() {
        return Vec::new();
    }
    let deleted: std::collections::HashSet<&Path> =
        deleted_files.iter().map(PathBuf::as_path).collect();
    untraced
        .keys()
        .filter(|path| deleted.contains(path.as_path()))
        .map(|path| untraced_deleted_file_warning(framework, root, path))
        .collect()
}
