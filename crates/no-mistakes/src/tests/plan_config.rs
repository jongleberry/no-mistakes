use super::TestFramework;

pub fn framework_name(framework: TestFramework) -> &'static str {
    match framework {
        TestFramework::Playwright => "playwright",
        TestFramework::Vitest => "vitest",
        TestFramework::Dotnet => "dotnet",
        TestFramework::Swift => "swift",
        TestFramework::Python => "python",
        TestFramework::Go => "go",
        TestFramework::Cargo => "cargo",
        TestFramework::Rails => "rails",
        TestFramework::Php => "php",
        TestFramework::Java => "java",
        TestFramework::Kotlin => "kotlin",
        TestFramework::Elixir => "elixir",
        TestFramework::Dart => "dart",
        TestFramework::Bun => "bun",
        TestFramework::Node => "node",
        TestFramework::Jest => "jest",
    }
}
