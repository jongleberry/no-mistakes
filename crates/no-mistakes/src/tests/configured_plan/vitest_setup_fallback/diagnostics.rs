use super::{
    config_path, is_unsafe, project_name, relative_path, ConfigProject, Path, TestFramework,
    VitestSetupDependency, Warning,
};

pub(crate) fn warnings(root: &Path, projects: Option<&[ConfigProject]>) -> Vec<Warning> {
    let mut warnings = projects
        .unwrap_or_default()
        .iter()
        .flat_map(|project| {
            project
                .vitest_setup
                .iter()
                .filter(|setup| is_unsafe(setup))
                .map(|setup| warning(root, project, setup))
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

pub(in crate::tests::configured_plan) fn framework_warnings(
    framework: TestFramework,
    root: &Path,
    projects: Option<&[ConfigProject]>,
) -> Vec<Warning> {
    if framework == TestFramework::Vitest {
        warnings(root, projects)
    } else {
        Vec::new()
    }
}

fn warning(root: &Path, project: &ConfigProject, setup: &VitestSetupDependency) -> Warning {
    let config = config_path(root, project, setup);
    let declaration = relative_path(root, &setup.declaration_path);
    let project = project_name(project);
    let (r#type, message) = if let Some(specifier) = &setup.unresolved_config_extends {
        (
            "vitest-config-extends-unresolved",
            format!(
                "Vitest config `extends` for project `{project}` in `{declaration}` at line {} could not resolve `{specifier}`.",
                setup.declaration_line,
            ),
        )
    } else if let Some(specifier) = &setup.specifier {
        (
            "vitest-setup-unresolved",
            format!(
                "Vitest `{}` for project `{project}` in `{declaration}` at line {} could not resolve `{specifier}`.",
                setup.field.as_str(),
                setup.declaration_line,
            ),
        )
    } else {
        (
            "vitest-setup-dynamic",
            format!(
                "Vitest `{}` for project `{project}` in `{declaration}` at line {} is dynamic.",
                setup.field.as_str(),
                setup.declaration_line,
            ),
        )
    };
    Warning {
        r#type: r#type.to_string(),
        message,
        file: config,
        line: Some(setup.declaration_line),
    }
}

pub(super) fn fallback_warning(root: &Path, setup: &VitestSetupDependency) -> Warning {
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
            "Use a literal array of resolvable setup module paths.",
        )
    };
    crate::tests::unresolved_config::warning(
        relative_path(root, &setup.declaration_path),
        setup.declaration_line,
        format!(
            "Vitest `{field}` expression `{}` could not be resolved statically. {rewrite}",
            expression.escape_debug()
        ),
    )
}
