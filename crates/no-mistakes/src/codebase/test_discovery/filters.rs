use super::python_layout::is_python_test_name;
use super::types::TestRunner;
use crate::integration_tests::types::ConfigProject;

pub use crate::codebase::testing_analysis::project_filter::{
    fallback_test_path, ProjectTestFilter,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

/// The tests that rules judge as part of this project.
#[doc(hidden)]
pub fn compile_project_filter(project: &ConfigProject) -> anyhow::Result<ProjectTestFilter> {
    let filter = ProjectTestFilter::from_patterns(&project.include, &project.exclude)?;
    if !project.matcher_warnings.is_empty()
        && project
            .matcher_warnings
            .iter()
            .all(|warning| warning.property == "testMatch")
    {
        // materialize_patterns reserves the first include for scoped fallback.
        let known = project.include.get(1..).unwrap_or_default();
        return Ok(filter.with_confirmed_include(
            crate::codebase::playwright_facts::paths::proof_globs(known)?,
        ));
    }
    Ok(filter)
}

pub(super) fn runner_project_filter(
    runner: TestRunner,
    project: &ConfigProject,
) -> anyhow::Result<ProjectTestFilter> {
    if runner == TestRunner::Vitest {
        return ProjectTestFilter::vitest(&project.include, &project.exclude, &[]);
    }
    compile_project_filter(project)
}

pub(super) fn compile_primary_filter(project: &ConfigProject) -> anyhow::Result<ProjectTestFilter> {
    use crate::integration_tests::project_config::build_globset;
    let filter = compile_project_filter(project)?;
    if project.unproven_include.is_empty() {
        return Ok(filter);
    }
    Ok(filter
        .with_possible(build_globset(&project.unproven_include)?)
        .with_confirmed_include(build_globset(&project.proven_include())?))
}

/// The tests that a config can own because its `root` can be any folder. They count
/// only for a test that no project matches.
pub(crate) fn compile_any_folder_filter(
    project: &ConfigProject,
) -> anyhow::Result<Option<ProjectTestFilter>> {
    let patterns = &project.any_folder;
    (!patterns.include.is_empty())
        .then(|| ProjectTestFilter::vitest(&patterns.include, &patterns.exclude, &[]))
        .transpose()
}

pub(super) fn swift_exclusions(
    root: &std::path::Path,
    target: &crate::codebase::swift::SwiftTargetFacts,
) -> Vec<String> {
    if target.guessed_root {
        return Vec::new();
    }
    target
        .roots
        .iter()
        .flat_map(|dir| {
            let scoped = target.root_excludes.get(dir).into_iter().flatten();
            target.exclude.iter().chain(scoped).flat_map(move |path| {
                let rel = crate::codebase::ts_source::relative_slash_path(root, &dir.join(path));
                let literal = super::literal_path_glob(&rel);
                [format!("{literal}/**"), literal]
            })
        })
        .collect()
}

// Unmatched files below a resolved test root are outside the manifest's
// membership. Keep conventional fallback for unrelated or unresolved roots.
pub(super) fn swift_target_covers(
    project: &ConfigProject,
    filter: &ProjectTestFilter,
    rel: &str,
) -> bool {
    project.runner_project_arg.is_some()
        && (filter.excludes(rel)
            || project
                .scope
                .as_deref()
                .is_some_and(|scope| std::path::Path::new(rel).starts_with(scope)))
}

pub(crate) fn fallback_runner_match(runner: TestRunner, rel: &str) -> bool {
    if crate::codebase::testing_analysis::snapshot_files::is_snapshot_path(rel) {
        return false;
    }
    match runner {
        TestRunner::Dotnet => is_dotnet_test_path(rel),
        TestRunner::Vitest => {
            fallback_test_path(rel)
                && !rel.split('/').any(|component| component == "playwright")
                && !has_path_segment_pair(rel, "tests", "e2e")
                && !rel.starts_with("specs/")
        }
        TestRunner::Playwright => {
            fallback_test_path(rel)
                && (rel.contains("/tests/e2e/")
                    || rel.starts_with("tests/e2e/")
                    || rel.contains("/playwright/")
                    || rel.starts_with("playwright/")
                    || rel.starts_with("specs/"))
        }
        TestRunner::Swift => rel.contains("/Tests/") && rel.ends_with(".swift"),
        TestRunner::Python => is_python_test_path(rel),
        TestRunner::Go => rel.ends_with("_test.go"),
        TestRunner::Cargo => is_cargo_test_path(rel),
        TestRunner::Rails => {
            rel.ends_with("_spec.rb") || rel.ends_with("_test.rb") || minitest_prefix(rel)
        }
        TestRunner::Php => rel.ends_with("Test.php") || rel.contains("/tests/"),
        TestRunner::Java => is_java_test_path(rel),
        TestRunner::Kotlin => is_kotlin_test_path(rel),
        TestRunner::Elixir => is_elixir_test_path(rel),
        TestRunner::Dart => is_dart_test_path(rel),
        TestRunner::Bun | TestRunner::Node => false,
        TestRunner::Jest => fallback_test_path(rel),
    }
}

pub(super) fn minitest_prefix(rel: &str) -> bool {
    let Some((dir, name)) = rel.rsplit_once('/') else {
        return false;
    };
    name.starts_with("test_")
        && name.ends_with(".rb")
        && name != "test_helper.rb"
        && dir.split('/').any(|part| part == "test")
}

fn is_python_test_path(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with(".py") && (is_python_test_name(name) || rel.contains("/tests/"))
}

fn is_cargo_test_path(rel: &str) -> bool {
    let slash = no_mistakes_invocation::RepoPath::slash_os_display(std::path::Path::new(rel));
    slash.contains("/tests/") && slash.ends_with(".rs")
        || slash.ends_with("/tests.rs")
        || slash.ends_with("_test.rs")
}

fn is_java_test_path(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with("Test.java") || name.ends_with("Tests.java") || name.ends_with("IT.java")
}

fn is_kotlin_test_path(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with("Test.kt") || name.ends_with("Tests.kt") || name.ends_with("IT.kt")
}

fn is_elixir_test_path(rel: &str) -> bool {
    // Mix compiles `.ex` files as library code, never `.exs`: every
    // `*_test.exs` is a suite wherever it sits, including inside `lib/`.
    rel.rsplit('/').next().unwrap_or(rel).ends_with("_test.exs")
}

fn is_dart_test_path(rel: &str) -> bool {
    // Suffix-only here: a `*_test.dart` under the owning package's `lib/` is
    // excluded only when discovery proves it declares no top-level `main`
    // (see dart_proven_non_suite), which needs package roots and parsed
    // sources this name-only matcher does not have.
    rel.rsplit('/')
        .next()
        .unwrap_or(rel)
        .ends_with("_test.dart")
}

fn has_path_segment_pair(path: &str, first: &str, second: &str) -> bool {
    let mut segments = path.split('/');
    let mut previous = segments.next().unwrap_or("");
    for current in segments {
        if previous == first && current == second {
            return true;
        }
        previous = current;
    }
    false
}

fn is_dotnet_test_path(rel: &str) -> bool {
    rel.ends_with(".cs")
        && (rel.contains("/Tests/")
            || rel.contains(".Tests/")
            || rel.contains("/tests/")
            || rel.contains(".Test/"))
}
