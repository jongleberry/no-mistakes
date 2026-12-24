fn is_python_native(rel: &str, root: &Path, config: &NoMistakesConfig) -> bool {
    under_roots(rel, &config.tests.python.packages)
        && (is_python_manifest(rel) || (rel.ends_with(".py") && !is_python_test(rel)))
        || is_named_manifest(root, &config.tests.python.packages, rel, "pyproject.toml")
}

/// Whether `rel` is a Python file that no runner collects by its name.
///
/// Discovery reads an existing file below `tests/` to tell a helper from a test.
/// A deleted one only has its name left, and a test can still import it.
pub(super) fn is_python_helper_name(
    framework: TestFramework,
    config: &NoMistakesConfig,
    rel: &str,
) -> bool {
    framework == TestFramework::Python
        && rel.ends_with(".py")
        && !has_python_test_name(rel)
        && under_roots(rel, &config.tests.python.packages)
}

fn is_python_test(rel: &str) -> bool {
    rel.ends_with(".py") && (has_python_test_name(rel) || rel.contains("/tests/"))
}

fn has_python_test_name(rel: &str) -> bool {
    is_python_test_name(rel.rsplit('/').next().unwrap_or(rel))
}

fn is_python_manifest(rel: &str) -> bool {
    rel.ends_with("pyproject.toml") || rel.ends_with("setup.cfg") || rel.ends_with("setup.py")
}
