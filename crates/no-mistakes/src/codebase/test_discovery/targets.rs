use super::swift_projects::xcode::XcodeTargetArgs;
use super::types::TestRunner;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

pub use crate::codebase::testing_analysis::discovered_tests::TestExecutionTarget;

pub(super) fn target_for(
    runner: TestRunner,
    config: Option<&str>,
    workspace: bool,
    project: Option<&str>,
    test_file: &str,
) -> TestExecutionTarget {
    target_for_with_base(runner, config, workspace, project, test_file, None)
}

pub(super) fn target_for_with_base(
    runner: TestRunner,
    config: Option<&str>,
    workspace: bool,
    project: Option<&str>,
    test_file: &str,
    swift_base: Option<&[String]>,
) -> TestExecutionTarget {
    target_for_with_options(
        runner, config, workspace, project, test_file, swift_base, None,
    )
}

pub(super) fn target_for_with_options(
    runner: TestRunner,
    config: Option<&str>,
    workspace: bool,
    project: Option<&str>,
    test_file: &str,
    swift_base: Option<&[String]>,
    xcode: Option<&XcodeTargetArgs>,
) -> TestExecutionTarget {
    assert_ne!(
        runner,
        TestRunner::Cargo,
        "Cargo targets require prepared manifest ownership"
    );
    if runner == TestRunner::Dotnet {
        return dotnet_target_for(config, project, test_file);
    }
    if runner == TestRunner::Swift {
        return swift_target_for(config, workspace, project, test_file, swift_base, xcode);
    }
    if let Some(target) =
        super::lang_targets::language_target_for(runner, config, project, test_file)
    {
        return target;
    }

    let mut runner_args = Vec::new();
    if let Some(config) = config {
        if runner == TestRunner::Bun {
            // Bun treats a separate optional config value as a test filter.
            runner_args.push(format!("--config={config}"));
        } else {
            let flag = if runner == TestRunner::Vitest && workspace {
                "--workspace"
            } else {
                "--config"
            };
            runner_args.extend([flag.to_string(), config.to_string()]);
        }
    }
    if let Some(project) = project.filter(|_| !matches!(runner, TestRunner::Node | TestRunner::Bun))
    {
        let flag = if runner == TestRunner::Jest {
            "--selectProjects"
        } else {
            "--project"
        };
        runner_args.push(flag.to_string());
        runner_args.push(project.to_string());
        if runner == TestRunner::Jest {
            runner_args.push("--runTestsByPath".into());
        }
    }
    runner_args.push(test_file_arg(runner, test_file));

    let base_command = match runner {
        TestRunner::Playwright => vec!["playwright".to_string(), "test".to_string()],
        TestRunner::Bun => vec!["bun".into(), "test".into()],
        TestRunner::Node => vec!["node".into(), "--test".into()],
        TestRunner::Jest => vec!["jest".to_string()],
        _ => vec!["vitest".to_string()],
    };

    TestExecutionTarget {
        runner: runner.as_str().to_string(),
        config: config.map(str::to_string),
        workspace,
        project: project.map(str::to_string),
        base_command,
        runner_args,
    }
}

fn dotnet_target_for(
    project_path: Option<&str>,
    project: Option<&str>,
    _test_file: &str,
) -> TestExecutionTarget {
    let mut runner_args = Vec::new();
    if let Some(project_path) = project_path {
        runner_args.push(project_path.to_string());
    }
    runner_args.push("--no-restore".to_string());

    TestExecutionTarget {
        runner: TestRunner::Dotnet.as_str().to_string(),
        config: project_path.map(str::to_string),
        workspace: false,
        project: project.map(str::to_string),
        base_command: vec!["dotnet".to_string(), "test".to_string()],
        runner_args,
    }
}

fn swift_target_for(
    package: Option<&str>,
    workspace: bool,
    project: Option<&str>,
    test_file: &str,
    swift_base: Option<&[String]>,
    xcode: Option<&XcodeTargetArgs>,
) -> TestExecutionTarget {
    if let Some(container) =
        package.filter(|path| path.ends_with(".xcodeproj") || path.ends_with(".xcworkspace"))
    {
        return super::swift_projects::xcode::xcodebuild_target_for(
            container, workspace, project, test_file, swift_base, xcode,
        );
    }
    let mut runner_args = Vec::new();
    if let Some(package) = package {
        runner_args.push("--package-path".to_string());
        runner_args.push(package.to_string());
    }
    runner_args.push("--filter".to_string());
    runner_args.push(
        project
            .unwrap_or_else(|| swift_filter_from_path(test_file))
            .to_string(),
    );

    TestExecutionTarget {
        runner: TestRunner::Swift.as_str().to_string(),
        config: package.map(str::to_string),
        workspace: false,
        project: project.map(str::to_string),
        base_command: swift_base
            .map(|argv| argv.to_vec())
            .unwrap_or_else(default_swift_base),
        runner_args,
    }
}

fn default_swift_base() -> Vec<String> {
    vec!["swift".to_string(), "test".to_string()]
}

fn swift_filter_from_path(test_file: &str) -> &str {
    test_file.split('/').rev().nth(1).unwrap_or(test_file)
}

fn test_file_arg(runner: TestRunner, test_file: &str) -> String {
    match runner {
        TestRunner::Dotnet => test_file.to_string(),
        TestRunner::Playwright => regex_escape(test_file),
        TestRunner::Vitest | TestRunner::Jest | TestRunner::Bun | TestRunner::Node => {
            test_file.to_string()
        }
        TestRunner::Swift
        | TestRunner::Python
        | TestRunner::Go
        | TestRunner::Cargo
        | TestRunner::Rails
        | TestRunner::Php
        | TestRunner::Java
        | TestRunner::Kotlin
        | TestRunner::Elixir => test_file.to_string(),
        TestRunner::Dart => test_file.to_string(),
    }
}

fn regex_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(
            ch,
            '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$'
        ) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}
