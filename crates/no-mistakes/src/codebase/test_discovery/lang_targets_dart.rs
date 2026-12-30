fn dart_target_for(package: Option<&str>, test_file: &str) -> TestExecutionTarget {
    let mut target = language_target(
        TestRunner::Dart,
        package,
        None,
        vec!["dart".to_string(), "test".to_string()],
        vec![slash(test_file).trim_start_matches("./").to_string()],
    );
    if let Some((cwd, path)) = nested_project_relative(package, test_file) {
        target.cwd = Some(cwd);
        target.runner_args = vec![path];
    }
    target
}
