use no_mistakes_core::tests::TestFramework;
use std::path::Path;

pub struct LanguageFallbackRule {
    pub(super) manifests: &'static [&'static str],
    pub(super) named_manifests: &'static [&'static str],
    source_extensions: &'static [&'static str],
    test_suffixes: &'static [&'static str],
    test_name_fn: Option<fn(&str) -> bool>,
    test_rel_suffixes: &'static [&'static str],
    test_folders: &'static [&'static str],
    test_folder_helper_extensions: &'static [(&'static str, &'static str)],
}

const BASE: LanguageFallbackRule = LanguageFallbackRule {
    manifests: &[],
    named_manifests: &[],
    source_extensions: &[],
    test_suffixes: &[],
    test_name_fn: None,
    test_rel_suffixes: &[],
    test_folders: &[],
    test_folder_helper_extensions: &[],
};

pub fn language_rule(framework: TestFramework) -> Option<LanguageFallbackRule> {
    Some(match framework {
        TestFramework::Python => LanguageFallbackRule {
            manifests: &["pyproject.toml", "setup.cfg", "setup.py"],
            named_manifests: &["pyproject.toml"],
            source_extensions: &[".py"],
            test_name_fn: Some(no_mistakes_core::codebase::test_discovery::is_python_test_name),
            ..BASE
        },
        TestFramework::Go => LanguageFallbackRule {
            manifests: &["go.mod"],
            named_manifests: &["go.mod"],
            source_extensions: &[".go"],
            test_suffixes: &["_test.go"],
            ..BASE
        },
        TestFramework::Cargo => LanguageFallbackRule {
            manifests: &["Cargo.toml"],
            named_manifests: &["Cargo.toml"],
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
            named_manifests: &["composer.json"],
            source_extensions: &[".php"],
            test_suffixes: &["Test.php"],
            ..BASE
        },
        TestFramework::Java => LanguageFallbackRule {
            manifests: &["pom.xml", "build.gradle", "build.gradle.kts"],
            named_manifests: &["pom.xml"],
            source_extensions: &[".java"],
            test_suffixes: &["Test.java", "Tests.java", "IT.java"],
            ..BASE
        },
        TestFramework::Kotlin => LanguageFallbackRule {
            manifests: &["build.gradle", "build.gradle.kts"],
            named_manifests: &["build.gradle.kts"],
            source_extensions: &[".kt"],
            test_suffixes: &["Test.kt", "Tests.kt", "IT.kt"],
            ..BASE
        },
        TestFramework::Elixir => LanguageFallbackRule {
            manifests: &["mix.exs"],
            named_manifests: &["mix.exs"],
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
            manifests: &["pubspec.yaml"],
            named_manifests: &["pubspec.yaml", "dart_test.yaml", "build.yaml"],
            source_extensions: &[".dart"],
            test_suffixes: &["_test.dart"],
            ..BASE
        },
        _ => return None,
    })
}

pub fn matches_rule(
    rule: &LanguageFallbackRule,
    rel: &str,
    root: &Path,
    roots: &[String],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> bool {
    if rule
        .named_manifests
        .iter()
        .any(|manifest| is_named_manifest(root, roots, rel, manifest))
    {
        return true;
    }
    if !under_roots(rel, roots) {
        return false;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    rule.manifests
        .iter()
        .any(|manifest| rel.ends_with(manifest))
        || (is_source_or_test_folder_helper(rel, rule)
            && !is_rule_test(rel, name, rule, root, roots, sources))
}

pub(super) fn under_roots(rel: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| {
        let root = normalize_root(root);
        root.is_empty() || root == "." || rel == root || rel.starts_with(&format!("{root}/"))
    })
}

fn is_named_manifest(root: &Path, roots: &[String], rel: &str, name: &str) -> bool {
    roots.iter().any(|entry| {
        let entry = normalize_root(entry);
        let expected = if entry.is_empty() || entry == "." {
            name.to_string()
        } else {
            format!("{entry}/{name}")
        };
        let resolved = no_mistakes_core::config::resolve(root, Path::new(&expected));
        super::slash_path(&super::relative_path(root, &resolved)) == rel || rel == expected
    })
}

pub(super) fn normalize_root(value: &str) -> String {
    let mut path = super::slash_path(value);
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.to_string();
    }
    path.trim_end_matches('/').to_string()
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
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> bool {
    if name.ends_with("_test.dart")
        && no_mistakes_core::codebase::dependencies::dart_library_without_main(
            root, rel, roots, sources,
        )
    {
        return false;
    }
    rule.test_suffixes.iter().any(|s| name.ends_with(s))
        || rule.test_name_fn.is_some_and(|f| f(name))
        || rule.test_rel_suffixes.iter().any(|s| rel.ends_with(s))
        || rule.test_folders.iter().any(|f| rel.contains(f))
}
