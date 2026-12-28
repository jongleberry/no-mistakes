use super::options::Language;

pub struct FrontendLayout {
    pub extensions: &'static [&'static str],
    pub patterns: &'static [&'static str],
    pub directories: &'static [&'static str],
    pub sources: &'static [&'static str],
}

impl Language {
    pub fn frontend_layout(self) -> Option<FrontendLayout> {
        let layout = match self {
            Self::Rust | Self::TypeScript => return None,
            Self::Python => FrontendLayout {
                extensions: &["py"],
                patterns: &["test_*.py", "*_test.py"],
                directories: &["tests"],
                sources: &["src"],
            },
            Self::Go => FrontendLayout {
                extensions: &["go"],
                patterns: &["*_test.go"],
                directories: &[],
                sources: &[],
            },
            Self::Ruby => FrontendLayout {
                extensions: &["rb"],
                patterns: &["*_spec.rb", "*_test.rb", "test_*.rb"],
                directories: &["spec", "test"],
                sources: &["lib", "app"],
            },
            Self::Php => FrontendLayout {
                extensions: &["php"],
                patterns: &["*Test.php"],
                directories: &["tests"],
                sources: &["src", "app"],
            },
            Self::Java => FrontendLayout {
                extensions: &["java"],
                patterns: &["*Test.java", "*Tests.java"],
                directories: &["src/test/java"],
                sources: &["src/main/java"],
            },
            Self::Kotlin => FrontendLayout {
                extensions: &["kt"],
                patterns: &["*Test.kt", "*Tests.kt"],
                directories: &[
                    "src/test/kotlin",
                    "src/commonTest/kotlin",
                    "src/jvmTest/kotlin",
                ],
                sources: &[
                    "src/main/kotlin",
                    "src/commonMain/kotlin",
                    "src/jvmMain/kotlin",
                ],
            },
            Self::Elixir => FrontendLayout {
                extensions: &["ex", "exs"],
                patterns: &["*_test.exs"],
                directories: &["test"],
                sources: &["lib"],
            },
            Self::Dart => FrontendLayout {
                extensions: &["dart"],
                patterns: &["*_test.dart"],
                directories: &["test"],
                sources: &["lib"],
            },
            Self::Swift => FrontendLayout {
                extensions: &["swift"],
                patterns: &["*Tests.swift", "*Test.swift"],
                directories: &["Tests"],
                sources: &["Sources"],
            },
            Self::Csharp => FrontendLayout {
                extensions: &["cs"],
                patterns: &["*Tests.cs", "*Test.cs"],
                directories: &["tests", "Tests"],
                sources: &["src", "Sources"],
            },
        };
        Some(layout)
    }

    pub fn name(self) -> &'static str {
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

    pub fn roots_key(self) -> &'static str {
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

    pub fn bootstrap_files(self) -> &'static [&'static str] {
        match self {
            Self::Python => &["conftest.py"],
            Self::Ruby => &["spec_helper.rb", "rails_helper.rb", "test_helper.rb"],
            Self::Elixir => &["test_helper.exs", "mix.exs"],
            Self::Swift => &["Package.swift"],
            _ => &[],
        }
    }
}

pub fn test_target_stem(name: &str) -> Option<&str> {
    [".Tests", "Tests", ".Test", "Test"]
        .iter()
        .find_map(|&suffix| name.strip_suffix(suffix).filter(|stem| !stem.is_empty()))
}
