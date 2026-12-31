use super::{
    config_path, is_unsafe, project_name, relative_path, ConfigProject, Path, TestFramework,
    VitestSetupDependency, Warning,
};

#[cfg(any(test, feature = "test-support"))]
pub fn warnings(root: &Path, projects: Option<&[ConfigProject]>) -> Vec<Warning> {
    warnings_for_framework(TestFramework::Vitest, root, projects)
}

pub fn warnings_for_framework(
    framework: TestFramework,
    root: &Path,
    projects: Option<&[ConfigProject]>,
) -> Vec<Warning> {
    let mut warnings = projects
        .unwrap_or_default()
        .iter()
        .flat_map(|project| {
            project
                .vitest_setup
                .iter()
                .filter(|setup| is_unsafe(setup))
                .map(|setup| warning(framework, root, project, setup))
        })
        .collect::<Vec<_>>();
    warnings.sort_by(|left, right| {
        (&left.file, &left.r#type, &left.message).cmp(&(&right.file, &right.r#type, &right.message))
    });
    warnings.dedup_by(|left, right| {
        left.r#type == right.r#type && left.file == right.file && left.message == right.message
    });
    warnings
}

pub fn framework_warnings(
    framework: TestFramework,
    root: &Path,
    projects: Option<&[ConfigProject]>,
) -> Vec<Warning> {
    if matches!(
        framework,
        TestFramework::Vitest | TestFramework::Jest | TestFramework::Playwright
    ) {
        warnings_for_framework(framework, root, projects)
    } else {
        Vec::new()
    }
}

pub fn runner(framework: TestFramework) -> (&'static str, &'static str) {
    match framework {
        TestFramework::Playwright => ("Playwright", "playwright"),
        TestFramework::Jest => ("Jest", "jest"),
        _ => ("Vitest", "vitest"),
    }
}

fn warning(
    framework: TestFramework,
    root: &Path,
    project: &ConfigProject,
    setup: &VitestSetupDependency,
) -> Warning {
    let config = config_path(root, project, setup);
    let declaration = relative_path(root, &setup.declaration_path);
    let project = project_name(project);
    let (label, prefix) = runner(framework);
    let (r#type, message) = if let Some(specifier) = &setup.unresolved_config_extends {
        (
            format!("{prefix}-config-extends-unresolved"),
            format!(
                "{label} config `extends` for project `{project}` in `{declaration}` at line {} could not resolve `{specifier}`.",
                setup.declaration_line,
            ),
        )
    } else if let Some(specifier) = &setup.specifier {
        (
            format!("{prefix}-setup-unresolved"),
            format!(
                "{label} `{}` for project `{project}` in `{declaration}` at line {} could not resolve `{specifier}`.",
                setup.field.as_str(),
                setup.declaration_line,
            ),
        )
    } else {
        (
            format!("{prefix}-setup-dynamic"),
            format!(
                "{label} `{}` for project `{project}` in `{declaration}` at line {} is dynamic.",
                setup.field.as_str(),
                setup.declaration_line,
            ),
        )
    };
    Warning {
        r#type,
        message,
        file: config,
        line: Some(setup.declaration_line),
    }
}

pub fn fallback_warning(
    framework: TestFramework,
    root: &Path,
    setup: &VitestSetupDependency,
) -> Warning {
    let (label, _) = runner(framework);
    let (field, expression, rewrite) = if let Some(extends) = &setup.unresolved_config_extends {
        (
            "extends",
            extends.as_str(),
            "Use a relative path to a readable config file or inline the config object.",
        )
    } else {
        (
            setup.field.as_str(),
            setup
                .dynamic_expression
                .as_deref()
                .or(setup.specifier.as_deref())
                .unwrap_or("<dynamic expression>"),
            match setup.field {
                no_mistakes_core::integration_tests::types::VitestSetupField::Runner
                | no_mistakes_core::integration_tests::types::VitestSetupField::Environment
                | no_mistakes_core::integration_tests::types::VitestSetupField::SnapshotEnvironment => {
                    "Use a literal, resolvable module path."
                }
                no_mistakes_core::integration_tests::types::VitestSetupField::PoolOptionsWorkers
                | no_mistakes_core::integration_tests::types::VitestSetupField::CloudflareTest => {
                    "Use static Wrangler config and Worker entrypoint options."
                }
                _ => "Use a literal array of resolvable setup module paths.",
            },
        )
    };
    no_mistakes_core::tests::unresolved_config::warning(
        relative_path(root, &setup.declaration_path),
        setup.declaration_line,
        format!(
            "{label} `{field}` expression `{}` could not be resolved statically. {rewrite}",
            expression.escape_debug()
        ),
    )
}
