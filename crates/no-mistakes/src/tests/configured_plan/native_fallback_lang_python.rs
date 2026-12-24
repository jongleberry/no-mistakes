fn is_python_native(rel: &str, root: &Path, config: &NoMistakesConfig) -> bool {
    under_roots(rel, &config.tests.python.packages)
        && (is_python_manifest(rel) || (rel.ends_with(".py") && !is_python_test(rel)))
        || is_named_manifest(root, &config.tests.python.packages, rel, "pyproject.toml")
}

fn is_python_test(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with(".py") && (is_python_test_name(name) || rel.contains("/tests/"))
}

fn is_python_manifest(rel: &str) -> bool {
    rel.ends_with("pyproject.toml") || rel.ends_with("setup.cfg") || rel.ends_with("setup.py")
}
