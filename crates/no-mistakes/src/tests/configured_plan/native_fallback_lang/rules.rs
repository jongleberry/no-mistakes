use crate::tests::TestFramework;
use std::path::Path;

pub(super) struct LanguageFallbackRule {
    pub(super) manifests: &'static [&'static str],
    pub(super) named_manifest: Option<&'static str>,
    source_extensions: &'static [&'static str],
    test_suffixes: &'static [&'static str],
    test_name_fn: Option<fn(&str) -> bool>,
    test_rel_suffixes: &'static [&'static str],
    test_folders: &'static [&'static str],
    test_folder_helper_extensions: &'static [(&'static str, &'static str)],
}

const BASE: LanguageFallbackRule = LanguageFallbackRule {
    manifests: &[],
    named_manifest: None,
    source_extensions: &[],
    test_suffixes: &[],
    test_name_fn: None,
    test_rel_suffixes: &[],
    test_folders: &[],
    test_folder_helper_extensions: &[],
};

pub(super) fn language_rule(framework: TestFramework) -> Option<LanguageFallbackRule> {
    Some(match framework {
        TestFramework::Python => LanguageFallbackRule {
            manifests: &["pyproject.toml", "setup.cfg", "setup.py"],
            named_manifest: Some("pyproject.toml"),
            source_extensions: &[".py"],
            test_name_fn: Some(no_mistakes::codebase::test_discovery::is_python_test_name),
            ..BASE
        },
        TestFramework::Go => LanguageFallbackRule {
            manifests: &["go.mod"],
            named_manifest: Some("go.mod"),
            source_extensions: &[".go"],
            test_suffixes: &["_test.go"],
            ..BASE
        },
        TestFramework::Cargo => LanguageFallbackRule {
            manifests: &["Cargo.toml"],
            named_manifest: Some("Cargo.toml"),
            source_extensions: &[".rs"],
            test_suffixes: &["_test.rs"],
            test_rel_suffixes: &["/tests.rs"],
            test_folders: &["/tests/"],
            ..BASE
        },
        TestFramework::Rails => LanguageFallbackRule {
            manifests: &["Gemfile"],
            source_extensions: &[".rb"],
            test_suffixes: &["_spec.rb", "_test.rb"],
            ..BASE
        },
        TestFramework::Php => LanguageFallbackRule {
            manifests: &["composer.json"],
            named_manifest: Some("composer.json"),
            source_extensions: &[".php"],
            test_suffixes: &["Test.php"],
            ..BASE
        },
        TestFramework::Java => LanguageFallbackRule {
            manifests: &["pom.xml", "build.gradle", "build.gradle.kts"],
            named_manifest: Some("pom.xml"),
            source_extensions: &[".java"],
            test_suffixes: &["Test.java", "Tests.java", "IT.java"],
            ..BASE
        },
        TestFramework::Kotlin => LanguageFallbackRule {
            manifests: &["build.gradle", "build.gradle.kts"],
            named_manifest: Some("build.gradle.kts"),
            source_extensions: &[".kt"],
            test_suffixes: &["Test.kt", "Tests.kt", "IT.kt"],
            ..BASE
        },
        TestFramework::Elixir => LanguageFallbackRule {
            manifests: &["mix.exs"],
            named_manifest: Some("mix.exs"),
            source_extensions: &[".ex"],
            test_suffixes: &["_test.exs"],
            test_folder_helper_extensions: &[("test", ".exs")],
            ..BASE
        },
        TestFramework::Dart => LanguageFallbackRule {
            // `dart_test.yaml` decides which tests run and pass (tags,
            // platforms, paths); `build.yaml` decides what build_runner
            // generates. Neither impact is traceable, so both fall back like
            // the package manifest.
            manifests: &["pubspec.yaml", "dart_test.yaml", "build.yaml"],
            named_manifest: Some("pubspec.yaml"),
            source_extensions: &[".dart"],
            test_suffixes: &["_test.dart"],
            ..BASE
        },
        _ => return None,
    })
}

pub(super) fn matches_rule(
    rule: &LanguageFallbackRule,
    rel: &str,
    root: &Path,
    roots: &[String],
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> bool {
    if rule
        .named_manifest
        .is_some_and(|manifest| super::is_named_manifest(root, roots, rel, manifest))
    {
        return true;
    }
    if !super::under_roots(rel, roots) {
        return false;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    rule.manifests
        .iter()
        .any(|manifest| rel.ends_with(manifest))
        || (is_source_or_test_folder_helper(rel, rule)
            && !is_rule_test(rel, name, rule, root, roots, sources))
}

fn is_source_or_test_folder_helper(rel: &str, rule: &LanguageFallbackRule) -> bool {
    rule.source_extensions.iter().any(|ext| rel.ends_with(ext))
        || rule
            .test_folder_helper_extensions
            .iter()
            .any(|(folder, ext)| rel.ends_with(ext) && in_folder(rel, folder))
}

fn in_folder(rel: &str, folder: &str) -> bool {
    rel.starts_with(&format!("{folder}/")) || rel.contains(&format!("/{folder}/"))
}

fn is_rule_test(
    rel: &str,
    name: &str,
    rule: &LanguageFallbackRule,
    root: &Path,
    roots: &[String],
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> bool {
    // Elixir keeps no exclusion: Mix compiles `.ex` files as library code,
    // never `.exs`, so every `*_test.exs` is a suite wherever it sits.
    // Dart library code is not a suite, but only when the file proves it by
    // declaring no top-level `main`; an unreadable file stays a test because
    // a missed test is worse than an extra one.
    if name.ends_with("_test.dart") {
        let manifests = std::collections::BTreeSet::new();
        if crate::codebase::dependencies::in_owning_package_lib(rel, roots, &manifests) {
            let os_path =
                no_mistakes_invocation::RepoPath::from_relative_os_path(std::path::Path::new(rel))
                    .ok()
                    .map(|repo_rel| repo_rel.to_os_path(root));
            let source = os_path.and_then(|path| {
                no_mistakes::codebase::lang_frontends::source_text::read_frontend_source(
                    &path, sources,
                )
                .ok()
            });
            if crate::codebase::dependencies::dart_proven_non_suite(
                rel,
                roots,
                &manifests,
                source.as_deref(),
            ) {
                return false;
            }
        }
    }
    rule.test_suffixes.iter().any(|s| name.ends_with(s))
        || rule.test_name_fn.is_some_and(|f| f(name))
        || rule.test_rel_suffixes.iter().any(|s| rel.ends_with(s))
        || rule.test_folders.iter().any(|f| rel.contains(f))
}
