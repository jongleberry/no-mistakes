use super::{PlanArgs, PreparedTestPlanRequest, TestFramework, TestPlan, Warning};
use no_mistakes::integration_tests::types::ConfigProject;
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
    gaps: &std::collections::BTreeMap<std::path::PathBuf, u32>,
    projects: &[ConfigProject],
    plan: &mut TestPlan,
) {
    super::push_runner_warnings(
            root,
            gaps.iter().map(|(path, line)| {
                (path.as_path(), *line, "Cannot resolve all Jest projects or matchers. Use static configuration objects and literal arrays.".to_string())
            }),
            "Jest configuration could not be resolved statically",
            plan,
        );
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
