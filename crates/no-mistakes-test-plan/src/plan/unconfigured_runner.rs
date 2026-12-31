use no_mistakes_core::tests::configured_plan::{
    discover_framework_tests_for_runner_presence, framework_name,
};
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{PlanArgs, TestFramework, TestPlan, Warning};

pub(super) fn apply(args: &PlanArgs, prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    let Some(framework) = args.framework else {
        return;
    };
    if !plan.selected_tests.is_empty() {
        return;
    }
    let discovery_args = PlanArgs {
        include_glob: Vec::new(),
        ..args.clone()
    };
    let Ok(discovered) =
        discover_framework_tests_for_runner_presence(&discovery_args, framework, prepared)
    else {
        return;
    };
    if !discovered.tests.is_empty()
        || discovery_inconclusive(&discovered)
        || (matches!(framework, TestFramework::Vitest | TestFramework::Playwright)
            && discovered.has_runner_projects())
        || plan.fallback_triggered
    {
        return;
    }
    let mut present = crate::runner_presence::configured_test_frameworks(&prepared.config);
    for candidate in [TestFramework::Vitest, TestFramework::Playwright] {
        if present.contains(&candidate) {
            continue;
        }
        let proves = if candidate == framework {
            runner_discovery_proves(Some(&discovered))
        } else {
            runner_discovery_proves(
                discover_framework_tests_for_runner_presence(&discovery_args, candidate, prepared)
                    .ok()
                    .as_ref(),
            )
        };
        if proves {
            present.push(candidate);
        }
    }
    let configured = crate::runner_presence::all_test_frameworks()
        .into_iter()
        .filter(|runner| present.contains(runner))
        .collect::<Vec<_>>();
    if configured.is_empty() || configured.contains(&framework) {
        return;
    }
    let requested = framework_name(framework);
    let config_key = runner_config_key(framework, requested);
    let configured_names = configured
        .iter()
        .map(|runner| format!("`{}`", framework_name(*runner)))
        .collect::<Vec<_>>()
        .join(", ");
    plan.warnings.push(Warning {
        r#type: "unconfigured-test-runner".into(),
        file: config_key.clone(),
        line: None,
        message: format!(
            "`tests plan {requested}` requests the unconfigured runner `{requested}`; configured runners: {configured_names}. Configure `{config_key}` or choose a configured runner."
        ),
    });
}

fn runner_discovery_proves(
    discovered: Option<&no_mistakes_core::codebase::test_discovery::DiscoveredTests>,
) -> bool {
    discovered.is_none_or(|discovered| {
        discovered.has_runner_projects() || discovery_inconclusive(discovered)
    })
}

fn discovery_inconclusive(
    discovered: &no_mistakes_core::codebase::test_discovery::DiscoveredTests,
) -> bool {
    !discovered.warnings.is_empty() || !discovered.failed_projects.is_empty()
}

fn runner_config_key(framework: TestFramework, requested: &str) -> String {
    if framework == TestFramework::Cargo {
        "tests.rust".into()
    } else {
        format!("tests.{requested}")
    }
}
