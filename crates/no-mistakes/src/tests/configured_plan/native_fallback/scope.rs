use super::{
    dotnet, dotnet_fallback_tests, slash_path, swift_manifest_fallback_tests, NativeFallbackScope,
    NoMistakesConfig, Path, PathBuf, TestFramework,
};

pub(in crate::tests::configured_plan) fn native_fallback_tests(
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
