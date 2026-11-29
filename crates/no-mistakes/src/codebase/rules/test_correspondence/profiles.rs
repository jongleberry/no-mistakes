use super::options::Language;
use crate::codebase::dependencies::graph::EdgeKind;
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
                edges: &[DotnetUsing, DotnetReference],
            },
        };
        Some(profile)
    }

    pub(super) fn package_roots(self, root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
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
        let mut roots: Vec<_> = entries.iter().filter_map(|entry| {
            let path = root.join(entry);
            let directory = if is_manifest { path.parent()? } else { &path };
            Some(crate::codebase::ts_resolver::normalize_path(directory))
        }).collect();
        if self == Self::Csharp && roots.is_empty() {
            roots.extend(tests.dotnet.projects.values().filter_map(|project| {
                let path = root.join(&project.project);
                Some(crate::codebase::ts_resolver::normalize_path(path.parent()?))
            }));
        }
        roots
    }
}
