use super::Language;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use crate::fx::FxHashMap;
use no_mistakes_rules_testing::test_correspondence::subjects;
use std::path::{Path, PathBuf};

pub(super) fn frontend_edges(language: Language) -> Option<&'static [EdgeKind]> {
    use EdgeKind::{PythonImport, PythonReference, GoImport, GoReference, RubyRequire, RubyReference, PhpUse, JavaImport, JavaReference, KotlinImport, KotlinReference, ElixirImport, ElixirReference, DartImport, DartReference, SwiftImport, SwiftReference, DotnetReference};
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
    subjects::dotnet_project_subjects(&graph.dotnet_configured_projects, |test| {
        graph.dependencies_of_node(&NodeId::file(test)).into_iter().flatten()
            .filter(|(_, kind)| *kind == EdgeKind::DotnetProjectDependency)
            .filter_map(|(target, _)| target.as_file())
    })
}

pub(super) fn subject_edge(language: Language, kind: EdgeKind) -> bool {
    match language {
        Language::Rust => kind == EdgeKind::RustUse,
        Language::TypeScript => matches!(kind, EdgeKind::Import | EdgeKind::Require
            | EdgeKind::ConditionalRequire | EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport
            | EdgeKind::WorkspaceImport | EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport),
        _ => frontend_edges(language).is_some_and(|edges| edges.contains(&kind)),
    }
}

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
