use super::{PlanArgs, PreparedTestPlanRequest, TestFramework, TestPlan, Warning};
use no_mistakes::integration_tests::types::ConfigProject;
use std::path::Path;

pub(super) fn apply(args: &PlanArgs, prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    if matches!(args.framework, None | Some(TestFramework::Jest)) {
        append(
            &prepared.root,
            prepared
                .setup_projects(TestFramework::Jest)
                .unwrap_or_default(),
            plan,
        );
    }
}

pub(in crate::tests) fn append(root: &Path, projects: &[ConfigProject], plan: &mut TestPlan) {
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
