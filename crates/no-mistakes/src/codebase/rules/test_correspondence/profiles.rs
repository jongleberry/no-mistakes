use super::Language;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn frontend_edges(language: Language) -> Option<&'static [EdgeKind]> {
    use EdgeKind::{
        DartImport, DartReference, DotnetReference, ElixirImport, ElixirReference, GoImport,
        GoReference, JavaImport, JavaReference, KotlinImport, KotlinReference, PhpReference,
        PhpUse, PythonImport, PythonReference, RubyReference, RubyRequire, SwiftImport,
        SwiftReference,
    };
    let edges: &'static [EdgeKind] = match language {
        Language::Rust | Language::TypeScript => return None,
        Language::Python => &[PythonImport, PythonReference],
        Language::Go => &[GoImport, GoReference],
        Language::Ruby => &[RubyRequire, RubyReference],
        Language::Php => &[PhpUse, PhpReference],
        Language::Java => &[JavaImport, JavaReference],
        Language::Kotlin => &[KotlinImport, KotlinReference],
        Language::Elixir => &[ElixirImport, ElixirReference],
        Language::Dart => &[DartImport, DartReference],
        Language::Swift => &[SwiftImport, SwiftReference],
        Language::Csharp => &[DotnetReference],
    };
    Some(edges)
}

#[doc(hidden)]
pub fn package_roots(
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

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
