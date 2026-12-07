use super::options::Language;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::FxHashMap;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) struct Profile {
    pub(super) extensions: &'static [&'static str],
    pub(super) patterns: &'static [&'static str],
    pub(super) directories: &'static [&'static str],
    pub(super) sources: &'static [&'static str],
    pub(super) edges: &'static [EdgeKind],
}

impl Language {
    pub(super) fn frontend(self) -> Option<Profile> {
        use EdgeKind::*;
        let profile = match self {
            Self::Rust | Self::TypeScript => return None,
            Self::Python => Profile {
                extensions: &["py"], patterns: &["test_*.py", "*_test.py"],
                directories: &["tests"], sources: &["src"], edges: &[PythonImport, PythonReference],
            },
            Self::Go => Profile {
                extensions: &["go"], patterns: &["*_test.go"],
                directories: &[], sources: &[], edges: &[GoImport, GoReference],
            },
            Self::Ruby => Profile {
                extensions: &["rb"], patterns: &["*_spec.rb", "*_test.rb", "test_*.rb"],
                directories: &["spec", "test"], sources: &["lib", "app"],
                edges: &[RubyRequire, RubyReference],
            },
            Self::Php => Profile {
                extensions: &["php"], patterns: &["*Test.php"],
                directories: &["tests"], sources: &["src", "app"], edges: &[PhpUse],
            },
            Self::Java => Profile {
                extensions: &["java"], patterns: &["*Test.java", "*Tests.java"],
                directories: &["src/test/java"], sources: &["src/main/java"],
                edges: &[JavaImport, JavaReference],
            },
            Self::Kotlin => Profile {
                extensions: &["kt"], patterns: &["*Test.kt", "*Tests.kt"],
                directories: &["src/test/kotlin", "src/commonTest/kotlin"],
                sources: &["src/main/kotlin", "src/commonMain/kotlin"],
                edges: &[KotlinImport, KotlinReference],
            },
            Self::Elixir => Profile {
                extensions: &["ex", "exs"], patterns: &["*_test.exs"],
                directories: &["test"], sources: &["lib"], edges: &[ElixirImport, ElixirReference],
            },
            Self::Dart => Profile {
                extensions: &["dart"], patterns: &["*_test.dart"],
                directories: &["test"], sources: &["lib"], edges: &[DartImport, DartReference],
            },
            Self::Swift => Profile {
                extensions: &["swift"], patterns: &["*Tests.swift", "*Test.swift"],
                directories: &["Tests"], sources: &["Sources"], edges: &[SwiftImport, SwiftReference],
            },
            Self::Csharp => Profile {
                extensions: &["cs"], patterns: &["*Tests.cs", "*Test.cs"],
                directories: &["tests", "Tests"], sources: &["src", "Sources"],
                edges: &[DotnetReference],
            },
        };
        Some(profile)
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Go => "go",
            Self::Ruby => "ruby",
            Self::Php => "php",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Elixir => "elixir",
            Self::Dart => "dart",
            Self::Swift => "swift",
            Self::Csharp => "csharp",
        }
    }

    pub(super) fn roots_key(self) -> &'static str {
        match self {
            Self::Rust | Self::TypeScript => "",
            Self::Python => "tests.python.packages",
            Self::Go => "tests.go.modules",
            Self::Ruby => "tests.rails.apps",
            Self::Php => "tests.php.apps",
            Self::Java => "tests.java.packages",
            Self::Kotlin => "tests.kotlin.packages",
            Self::Elixir => "tests.elixir.apps",
            Self::Dart => "tests.dart.packages",
            Self::Swift => "tests.swift.packages",
            Self::Csharp => "tests.dotnet.solutions or tests.dotnet.projects",
        }
    }

    pub(super) fn bootstrap_files(self) -> &'static [&'static str] {
        match self {
            Self::Python => &["conftest.py"],
            Self::Ruby => &["spec_helper.rb", "rails_helper.rb", "test_helper.rb"],
            Self::Elixir => &["test_helper.exs", "mix.exs"],
            Self::Swift => &["Package.swift"],
            _ => &[],
        }
    }

    pub(super) fn package_roots(self, root: &Path, config: &NoMistakesConfig, graph: &DepGraph) -> Vec<PathBuf> {
        let tests = &config.tests;
        let (entries, is_manifest) = match self {
            Self::Rust | Self::TypeScript => return Vec::new(),
            Self::Python => (&tests.python.packages, false),
            Self::Go => (&tests.go.modules, false),
            Self::Ruby => (&tests.rails.apps, false),
            Self::Php => (&tests.php.apps, false),
            Self::Java => (&tests.java.packages, false),
            Self::Kotlin => (&tests.kotlin.packages, false),
            Self::Elixir => (&tests.elixir.apps, false),
            Self::Dart => (&tests.dart.packages, false),
            Self::Swift => (&tests.swift.packages, false),
            Self::Csharp => (&tests.dotnet.solutions, true),
        };
        let mut roots: Vec<_> = entries.iter().map(|entry| {
            let path = crate::config::resolve(root, Path::new(entry));
            let directory = if is_manifest { path.parent().unwrap_or(&path) } else { &path };
            normalize_path(directory)
        }).collect();
        if self == Self::Csharp {
            roots.extend(graph.dotnet_configured_projects.iter()
                .filter_map(|(path, _)| path.parent().map(Path::to_path_buf)));
        }
        roots
    }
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

pub(super) fn test_target_stem(name: &str) -> Option<&str> {
    [".Tests", "Tests", ".Test", "Test"].iter().find_map(|&suffix| {
        name.strip_suffix(suffix).filter(|stem| !stem.is_empty())
    })
}

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
