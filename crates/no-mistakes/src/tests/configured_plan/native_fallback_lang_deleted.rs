/// Whether the deleted `rel` is a test helper: a file whose name no runner collects.
///
/// The folder says nothing here. An existing file in a test folder is traced to the
/// tests that use it, but a deleted one only has its name left, and a test can still
/// use it.
pub(super) fn is_deleted_helper(
    framework: TestFramework,
    config: &NoMistakesConfig,
    rel: &str,
) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let helper = match framework {
        TestFramework::Python => name.ends_with(".py") && !is_python_test_name(name),
        TestFramework::Php => name.ends_with(".php") && !name.ends_with("Test.php"),
        TestFramework::Java => name.ends_with(".java") && !is_junit_name(name, ".java"),
        TestFramework::Kotlin => name.ends_with(".kt") && !is_junit_name(name, ".kt"),
        // A script outside `test/`, such as `config/config.exs`, is no helper.
        TestFramework::Elixir => is_elixir_test(rel) && !name.ends_with("_test.exs"),
        TestFramework::Dart => name.ends_with(".dart") && !name.ends_with("_test.dart"),
        _ => false,
    };
    helper && under_roots(rel, configured_roots(framework, config))
}

fn is_junit_name(name: &str, extension: &str) -> bool {
    name.strip_suffix(extension).is_some_and(|class| {
        ["Test", "Tests", "IT"]
            .iter()
            .any(|suffix| class.ends_with(suffix))
    })
}
