use super::{PlanArgs, PreparedTestPlanRequest, TestFramework, TestPlan, Warning};
use no_mistakes::integration_tests::types::{ConfigProject, JestGap};
use std::path::Path;

pub(super) fn apply(args: &PlanArgs, prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    if matches!(args.framework, None | Some(TestFramework::Jest)) {
        append(
            &prepared.root,
            &prepared.prepared_test_projects.jest_gaps,
            prepared
                .setup_projects(TestFramework::Jest)
                .unwrap_or_default(),
            plan,
        );
    }
}

pub(in crate::tests) fn append(
    root: &Path,
    gaps: &std::collections::BTreeMap<(std::path::PathBuf, JestGap), u32>,
    projects: &[ConfigProject],
    plan: &mut TestPlan,
) {
    for (kind, message, reason) in [
        (
            JestGap::Unresolved,
            "Cannot resolve all Jest projects or matchers. Use static configuration objects and literal arrays.",
            "Jest configuration could not be resolved statically",
        ),
        (
            JestGap::IgnoredProjects,
            "Jest ignores the `projects` of this config because another config lists it as a project. Add it to `tests.jest.configs` to plan them.",
            "Jest projects of a listed config are not planned",
        ),
    ] {
        super::push_runner_warnings(
            root,
            gaps.iter()
                .filter(|((_, gap), _)| *gap == kind)
                .map(|((path, _), line)| (path.as_path(), *line, message.to_string())),
            reason,
            plan,
        );
    }
    for pattern in projects
        .iter()
        .flat_map(|project| &project.matcher_warnings)
    {
        plan.warnings.push(Warning {
            r#type: "jest-invalid-pattern".into(),
            file: super::super::plan::relative_path(root, &pattern.path),
            line: None,
            message: format!(
                "Skipped unsupported Jest {} pattern `{}`. Test selection may be incomplete.",
                pattern.property,
                pattern.expression.escape_debug(),
            ),
        });
    }
}
