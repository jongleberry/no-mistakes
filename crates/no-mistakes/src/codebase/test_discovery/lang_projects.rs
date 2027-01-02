use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::ConfigProject;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::types::TestRunner;

mod rails;
pub(super) use rails::rails_roots;

pub(super) fn language_projects(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
) -> Vec<ConfigProject> {
    let (roots, includes, project_arg) = match runner {
        TestRunner::Python => (
            config.tests.python.packages.as_slice(),
            python_includes(),
            None,
        ),
        TestRunner::Go => (config.tests.go.modules.as_slice(), go_includes(), None),
        TestRunner::Cargo => (
            config.tests.rust.packages.as_slice(),
            cargo_includes(),
            None,
        ),
        TestRunner::Rails => (config.tests.rails.apps.as_slice(), rails_includes(), None),
        TestRunner::Php => (
            config.tests.php.apps.as_slice(),
            php_includes(),
            config.tests.php.framework.as_deref(),
        ),
        TestRunner::Java => (config.tests.java.packages.as_slice(), java_includes(), None),
        TestRunner::Kotlin => (
            config.tests.kotlin.packages.as_slice(),
            kotlin_includes(),
            None,
        ),
        TestRunner::Elixir => (config.tests.elixir.apps.as_slice(), elixir_includes(), None),
        TestRunner::Dart => (config.tests.dart.packages.as_slice(), dart_includes(), None),
        _ => return Vec::new(),
    };
    if roots.is_empty() {
        return Vec::new();
    }
    let rails_roots = if runner == TestRunner::Rails {
        rails::rails_roots(visible_paths)
    } else {
        Default::default()
    };
    roots
        .iter()
        .map(|entry| project_for(root, runner, entry, includes, project_arg, &rails_roots))
        .collect()
}

pub(super) fn normalized_root(root: &Path, entry: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(entry)))
}

fn project_for(
    root: &Path,
    runner: TestRunner,
    entry: &str,
    includes: &[String],
    project_arg: Option<&str>,
    rails_roots: &std::collections::BTreeSet<PathBuf>,
) -> ConfigProject {
    let slash = entry.trim_end_matches('/');
    let package_root = normalized_root(root, slash);
    let config_spelling = configured_root_spelling(root, &package_root, slash);
    let runner_project_arg = match runner {
        TestRunner::Cargo => Some(cargo_package_name(&package_root, slash)),
        TestRunner::Php => project_arg.map(str::to_string),
        _ => None,
    };
    ConfigProject {
        config: Some(config_spelling),
        run_config: None,
        workspace: false,
        policy_name: Some(slash.to_string()),
        runner_project_arg,
        scope: Some(slash.to_string()),
        include: prefix_globs(root, &package_root, includes),
        exclude: Vec::new(),
        jest: None,
        directory_fallback: None,
        declared_deadlines: Default::default(),
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_conditions: Default::default(),
        jest_environment: Default::default(),
        runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
        additional_suites: if runner == TestRunner::Rails {
            rails::prefix_suites(root, &package_root, rails_roots)
        } else {
            Vec::new()
        },
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
    }
}

/// The checkout-relative spelling of a configured project root. Discovery
/// normalizes `..` and absolute spellings inside the checkout the same way,
/// so target construction can strip this spelling from repository-relative
/// test paths. A spelling that leaves the checkout keeps its configured form,
/// as does the checkout root itself.
fn configured_root_spelling(root: &Path, package_root: &Path, fallback: &str) -> String {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let Ok(relative) = package_root.strip_prefix(&root) else {
        return fallback.to_string();
    };
    let spelling = no_mistakes_invocation::RepoPath::slash_os_display(relative);
    if spelling.is_empty() {
        fallback.to_string()
    } else {
        spelling
    }
}

fn cargo_package_name(package_root: &Path, fallback: &str) -> String {
    let manifest = package_root.join("Cargo.toml");
    let Ok(source) = std::fs::read_to_string(&manifest) else {
        return fallback.to_string();
    };
    cargo_name_re()
        .captures(&source)
        .and_then(|cap| cap.get(1).map(|name| name.as_str().to_string()))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn cargo_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?m)^\s*name\s*=\s*"([^"]+)""#).expect("cargo name"))
}

fn python_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("python"))
}

fn go_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("go"))
}

fn cargo_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("cargo"))
}

fn rails_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("rails"))
}

fn php_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("php"))
}

fn java_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("java"))
}

fn kotlin_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("kotlin"))
}

fn elixir_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("elixir"))
}

fn dart_includes() -> &'static [String] {
    static GLOBS: OnceLock<Vec<String>> = OnceLock::new();
    GLOBS.get_or_init(|| crate::codebase::dependencies::test_globs("dart"))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "lang_projects/tests.rs"]
mod tests;
