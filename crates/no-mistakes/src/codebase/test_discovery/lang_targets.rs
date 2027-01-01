use super::targets::TestExecutionTarget;
use super::types::TestRunner;

pub(super) fn language_target_for(
    runner: TestRunner,
    config: Option<&str>,
    project: Option<&str>,
    test_file: &str,
) -> Option<TestExecutionTarget> {
    Some(match runner {
        TestRunner::Python => python_target_for(config, test_file),
        TestRunner::Go => go_target_for(config, test_file),
        TestRunner::Cargo => return None,
        TestRunner::Rails => rails_target_for(config, test_file),
        TestRunner::Php => php_target_for(config, project, test_file),
        TestRunner::Java => java_target_for(config, test_file),
        TestRunner::Kotlin => kotlin_target_for(config, test_file),
        TestRunner::Elixir => elixir_target_for(config, test_file),
        TestRunner::Dart => dart_target_for(config, test_file),
        TestRunner::Dotnet
        | TestRunner::Playwright
        | TestRunner::Vitest
        | TestRunner::Jest
        | TestRunner::Bun
        | TestRunner::Node
        | TestRunner::Swift => {
            return None;
        }
    })
}

fn python_target_for(package: Option<&str>, test_file: &str) -> TestExecutionTarget {
    let (base_command, runner_args) = if uses_unittest(test_file) {
        (
            vec![
                "python".to_string(),
                "-m".to_string(),
                "unittest".to_string(),
            ],
            vec![unittest_module(test_file)],
        )
    } else {
        (vec!["pytest".to_string()], vec![test_file.to_string()])
    };
    language_target(TestRunner::Python, package, None, base_command, runner_args)
}

/// The package's path from the root. `go_commands` names the module's folder
/// where Go needs it.
fn go_target_for(module: Option<&str>, test_file: &str) -> TestExecutionTarget {
    let package_dir = package_dir_from_test(test_file);
    language_target(
        TestRunner::Go,
        module,
        None,
        vec!["go".to_string(), "test".to_string()],
        vec![format!("./{}", package_dir.trim_start_matches("./"))],
    )
}

fn rails_target_for(app: Option<&str>, test_file: &str) -> TestExecutionTarget {
    let (base_command, runner_args) = if test_file.ends_with("_spec.rb") {
        (vec!["rspec".to_string()], vec![test_file.to_string()])
    } else {
        (
            vec!["bin/rails".to_string(), "test".to_string()],
            vec![test_file.to_string()],
        )
    };
    language_target(TestRunner::Rails, app, None, base_command, runner_args)
}

fn php_target_for(
    app: Option<&str>,
    framework: Option<&str>,
    test_file: &str,
) -> TestExecutionTarget {
    let (base_command, runner_args) = if framework == Some("laravel") {
        (
            vec!["php".to_string(), "artisan".to_string(), "test".to_string()],
            vec![test_file.to_string()],
        )
    } else {
        (vec!["phpunit".to_string()], vec![test_file.to_string()])
    };
    language_target(TestRunner::Php, app, framework, base_command, runner_args)
}

fn elixir_target_for(app: Option<&str>, test_file: &str) -> TestExecutionTarget {
    let path = slash(test_file).trim_start_matches("./").to_string();
    let mut target = language_target(
        TestRunner::Elixir,
        app,
        None,
        vec!["mix".to_string(), "test".to_string()],
        vec![path],
    );
    if let Some((cwd, path)) = nested_project_relative(app, test_file) {
        target.cwd = Some(cwd);
        target.runner_args = vec![path];
    }
    target
}

fn nested_project_relative(root: Option<&str>, test_file: &str) -> Option<(String, String)> {
    let root = slash(root?);
    let root = root.trim_start_matches("./").trim_end_matches('/');
    if root.is_empty() || root == "." {
        return None;
    }
    let path = slash(test_file).trim_start_matches("./").to_string();
    let relative = path.strip_prefix(&format!("{root}/"))?;
    (!relative.is_empty()).then(|| (root.to_string(), relative.to_string()))
}

include!("lang_targets_jvm.rs");
include!("lang_targets_dart.rs");

fn language_target(
    runner: TestRunner,
    config: Option<&str>,
    project: Option<&str>,
    base_command: Vec<String>,
    runner_args: Vec<String>,
) -> TestExecutionTarget {
    TestExecutionTarget {
        cwd: None,
        runner: runner.as_str().to_string(),
        config: config.map(str::to_string),
        workspace: false,
        project: project.map(str::to_string),
        base_command,
        runner_args,
    }
}

pub(super) fn configure_python(
    target: &mut TestExecutionTarget,
    file: &str,
    runner: &str,
    settings: Option<&str>,
) {
    let nested = nested_project_relative(target.config.as_deref(), file);
    let path = nested.as_ref().map_or(file, |(_, path)| path.as_str());
    if runner == "pytest" {
        target.base_command = vec!["pytest".into()];
        target.runner_args = vec![path.into()];
    } else {
        target.base_command = vec!["python".into(), "-m".into(), runner.into()];
        target.runner_args = vec![unittest_module(path)];
        if runner == "django" {
            target.base_command.push("test".into());
            target.runner_args.push(format!(
                "--settings={}",
                settings.expect("validated Django settings")
            ));
        }
    }
    target.cwd = nested.map(|(dir, _)| dir);
}

fn uses_unittest(test_file: &str) -> bool {
    slash(test_file)
        .rsplit('/')
        .next()
        .is_some_and(|name| name == "tests.py")
}

fn unittest_module(test_file: &str) -> String {
    let path = slash(test_file);
    let without_ext = path.strip_suffix(".py").unwrap_or(&path);
    without_ext.replace('/', ".")
}

fn package_dir_from_test(test_file: &str) -> String {
    slash(test_file)
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_else(|| ".".to_string())
}

fn slash(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_os_display(std::path::Path::new(path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "lang_targets/tests.rs"]
mod tests;
