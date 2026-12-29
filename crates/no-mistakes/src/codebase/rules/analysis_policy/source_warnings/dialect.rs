use super::NoMistakesConfig;
use crate::config::v2::{schema::TestPlanProjectDependency, test_plan::framework_plans};
use no_mistakes_rule_kernel::paths::{normalize_glob, without_dot_slash};
use std::borrow::Cow;

pub(super) fn warn(config: &NoMistakesConfig, warnings: &mut Vec<String>) {
    let plans = framework_plans(config);
    for (name, project) in &config.projects {
        // Both full-suite planning and Vitest CI coverage inherit the ordered
        // includes only for true. They never inherit the project's excludes.
        let inherited = plans.iter().any(|(_, plan)| {
            matches!(
                plan.full_suite_triggers.projects.get(name),
                Some(TestPlanProjectDependency::All(true))
            )
        });
        let field = format!("projects.{name}");
        if !inherited {
            inspect(
                warnings,
                &field,
                "include",
                &project.include,
                Scope::Project,
            );
        }
        inspect(
            warnings,
            &field,
            "exclude",
            &project.exclude,
            Scope::Project,
        );
    }
    for (index, command) in config.checks.commands.iter().enumerate() {
        let field = format!("checks.commands[{index}]");
        inspect(
            warnings,
            &field,
            "include",
            &command.include,
            Scope::Command,
        );
        inspect(
            warnings,
            &field,
            "exclude",
            &command.exclude,
            Scope::Command,
        );
    }
}

enum Scope {
    Project,
    Command,
}

fn inspect(warnings: &mut Vec<String>, field: &str, key: &str, values: &[String], scope: Scope) {
    for (index, raw) in values.iter().enumerate() {
        let path = match scope {
            Scope::Project => Cow::Borrowed(without_dot_slash(raw)),
            Scope::Command => Cow::Owned(normalize_glob(raw)),
        };
        let advice = if path.starts_with('!') {
            "treats `!` literally. Use separate include and exclude patterns."
        } else if key == "exclude"
            && raw.ends_with('/')
            && !path.is_empty()
            && (matches!(scope, Scope::Project) || globset::escape(&path) == path)
        {
            "does not exclude descendants. End the pattern with `/**` to exclude the subtree."
        } else {
            continue;
        };
        warnings.push(format!("{field}.{key}[{index}]: `{raw}` {advice}"));
    }
}
