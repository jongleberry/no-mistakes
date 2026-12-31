use super::native_fallback::slash_path;
use super::relative_path;
use crate::tests::TestFramework;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use std::path::{Path, PathBuf};

mod rules;
use rules::{language_rule, matches_rule};

pub(super) fn is_native_framework(framework: TestFramework) -> bool {
    matches!(framework, TestFramework::Dotnet | TestFramework::Swift)
        || language_rule(framework).is_some()
}

pub(super) fn is_language_native_change(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> bool {
    let Some(rule) = language_rule(framework) else {
        return false;
    };
    let rel = slash_path(rel);
    if framework == TestFramework::Go && rel.ends_with(".go") && !rel.ends_with("_test.go") {
        if let Some(build) = config.tests.go.build.as_ref() {
            let path = no_mistakes::config::resolve(root, Path::new(&rel));
            if no_mistakes::codebase::lang_frontends::go_file_matches_build(&path, build, sources)
                == Some(false)
            {
                return false;
            }
        }
    }
    matches_rule(
        &rule,
        &rel,
        root,
        &configured_roots(root, framework, config),
        sources,
    )
}

pub(super) fn is_linked_language_native_change(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    path: &Path,
    links: Option<&no_mistakes::codebase::dependencies::graph::LinkedInputs>,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> bool {
    let rel = slash_path(&relative_path(root, path));
    if is_language_native_change(framework, root, config, &rel, sources) {
        return true;
    }
    links.is_some_and(|inputs| {
        inputs.directory_aliases(path).iter().any(|alias| {
            let alias_rel = slash_path(&relative_path(root, alias));
            is_language_native_change(framework, root, config, &alias_rel, sources)
        })
    })
}

pub(super) fn owning_roots(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
    links: Option<&no_mistakes::codebase::dependencies::graph::LinkedInputs>,
) -> std::collections::BTreeSet<String> {
    let mut owners = std::collections::BTreeSet::new();
    owners.extend(owning_root(framework, root, config, trigger_file));
    if let Some(inputs) = links {
        for alias in inputs.directory_aliases(trigger_file) {
            owners.extend(owning_root(framework, root, config, &alias));
        }
    }
    owners
}

pub(super) fn language_fallback_tests(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
    links: Option<&no_mistakes::codebase::dependencies::graph::LinkedInputs>,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<PathBuf> {
    let owners = owning_roots(framework, root, config, trigger_file, links);
    if owners.is_empty() {
        return Vec::new();
    }
    all_tests
        .iter()
        .filter(|test| {
            discovered
                .targets_by_path
                .get(*test)
                .into_iter()
                .flatten()
                .filter_map(|target| target.config.as_ref())
                .any(|entry| {
                    if framework != TestFramework::Dart {
                        return owners.contains(&normalize_root(entry));
                    }
                    // Discovery preserves the configured spelling of the checkout root.
                    crate::codebase::dependencies::dart_package_roots(
                        root,
                        std::slice::from_ref(entry),
                    )
                    .iter()
                    .any(|path| owners.contains(path))
                })
        })
        .cloned()
        .collect()
}

pub(super) fn owning_root(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
) -> Option<String> {
    let rel = slash_path(&relative_path(root, trigger_file));
    configured_roots(root, framework, config)
        .iter()
        .map(|entry| normalize_root(entry))
        .filter(|entry| {
            entry.is_empty()
                || entry == "."
                || rel == *entry
                || rel.starts_with(&format!("{entry}/"))
        })
        .max_by_key(String::len)
}

fn configured_roots<'a>(
    root: &Path,
    framework: TestFramework,
    config: &'a NoMistakesConfig,
) -> std::borrow::Cow<'a, [String]> {
    std::borrow::Cow::Borrowed(match framework {
        TestFramework::Python => &config.tests.python.packages,
        TestFramework::Go => &config.tests.go.modules,
        TestFramework::Cargo => &config.tests.rust.packages,
        TestFramework::Rails => &config.tests.rails.apps,
        TestFramework::Php => &config.tests.php.apps,
        TestFramework::Java => &config.tests.java.packages,
        TestFramework::Kotlin => &config.tests.kotlin.packages,
        TestFramework::Elixir => &config.tests.elixir.apps,
        TestFramework::Dart => {
            return std::borrow::Cow::Owned(crate::codebase::dependencies::dart_package_roots(
                root,
                &config.tests.dart.packages,
            ));
        }
        _ => &[],
    })
}

fn under_roots(rel: &str, roots: &[String]) -> bool {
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
        slash_path(&relative_path(
            root,
            &no_mistakes::config::resolve(root, Path::new(&expected)),
        )) == rel
            || rel == expected
    })
}

fn normalize_root(value: &str) -> String {
    let mut path = slash_path(value);
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.to_string();
    }
    path.trim_end_matches('/').to_string()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "native_fallback_lang/tests.rs"]
mod tests;
