use super::Language;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use crate::fx::FxHashMap;
use no_mistakes_rules_testing::test_correspondence::language_meta::test_target_stem;
use std::path::{Path, PathBuf};

pub(super) fn frontend_edges(language: Language) -> Option<&'static [EdgeKind]> {
    use EdgeKind::*;
    let edges: &'static [EdgeKind] = match language {
        Language::Rust | Language::TypeScript => return None,
        Language::Python => &[PythonImport, PythonReference],
        Language::Go => &[GoImport, GoReference],
        Language::Ruby => &[RubyRequire, RubyReference],
        Language::Php => &[PhpUse],
        Language::Java => &[JavaImport, JavaReference],
        Language::Kotlin => &[KotlinImport, KotlinReference],
        Language::Elixir => &[ElixirImport, ElixirReference],
        Language::Dart => &[DartImport, DartReference],
        Language::Swift => &[SwiftImport, SwiftReference],
        Language::Csharp => &[DotnetReference],
    };
    Some(edges)
}

pub(super) fn package_roots(
    language: Language,
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
) -> Vec<PathBuf> {
    let tests = &config.tests;
    let (entries, is_manifest) = match language {
        Language::Rust | Language::TypeScript => return Vec::new(),
        Language::Python => (&tests.python.packages, false),
        Language::Go => (&tests.go.modules, false),
        Language::Ruby => (&tests.rails.apps, false),
        Language::Php => (&tests.php.apps, false),
        Language::Java => (&tests.java.packages, false),
        Language::Kotlin => (&tests.kotlin.packages, false),
        Language::Elixir => (&tests.elixir.apps, false),
        Language::Dart => (&tests.dart.packages, false),
        Language::Swift => (&tests.swift.packages, false),
        Language::Csharp => (&tests.dotnet.solutions, true),
    };
    let mut roots: Vec<_> = entries
        .iter()
        .map(|entry| {
            let path = crate::config::resolve(root, Path::new(entry));
            let directory = if is_manifest {
                path.parent().unwrap_or(&path)
            } else {
                &path
            };
            normalize_path(directory)
        })
        .collect();
    if language == Language::Csharp {
        roots.extend(
            graph
                .dotnet_configured_projects
                .iter()
                .filter_map(|(path, _)| path.parent().map(Path::to_path_buf)),
        );
    }
    roots
}

pub(super) fn dotnet_project_subjects(graph: &DepGraph) -> FxHashMap<PathBuf, PathBuf> {
    let projects: FxHashMap<&Path, _> = graph.dotnet_configured_projects.iter()
        .map(|(path, test)| (path.as_path(), *test || dotnet_source_stem(path).is_some()))
        .collect();
    projects.iter().filter_map(|(test, &is_test)| {
        if !is_test {
            return None;
        }
        let mut references = graph.dependencies_of_node(&NodeId::file(test)).into_iter().flatten()
            .filter(|(_, kind)| *kind == EdgeKind::DotnetProjectDependency)
            .filter_map(|(target, _)| target.as_file())
            .filter(|target| projects.get(*target) == Some(&false));
        let first = references.next()?;
        let target = if references.clone().next().is_none() {
            first
        } else {
            let stem = dotnet_source_stem(test)?;
            let mut named = std::iter::once(first).chain(references)
                .filter(|target| target.file_stem().is_some_and(|name| name == stem));
            let target = named.next()?;
            if named.next().is_some() {
                return None;
            }
            target
        };
        test.parent().zip(target.parent()).map(|(test, target)| (test.to_path_buf(), target.to_path_buf()))
    }).collect()
}


fn dotnet_source_stem(project: &Path) -> Option<&str> {
    project.file_stem().and_then(|stem| stem.to_str()).and_then(test_target_stem)
}

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
