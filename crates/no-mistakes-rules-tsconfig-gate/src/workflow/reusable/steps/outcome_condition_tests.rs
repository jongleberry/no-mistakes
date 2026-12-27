use super::*;
use crate::workflow::{
    conditions::{direct_inputs, inputs_with_matrix_values, MatrixState},
    reusable::model::{GithubEventContext, GithubRef},
};
use crate::ProjectSourceInputs;
use no_mistakes_workflow_topology::ci_graph::parse::parse_workflow_value;

fn scan_tracked(job: &str, projects: &[&str]) -> StepScan {
    let tracked: BTreeSet<String> = projects.iter().map(|p| p.to_string()).collect();
    let source_inputs: ProjectSourceInputs = projects
        .iter()
        .map(|p| (p.to_string(), BTreeSet::from([p.to_string()])))
        .collect();
    let job: Value = serde_yaml::from_str(job).unwrap();
    let workflow: Value = serde_yaml::from_str("'on': push").unwrap();
    let model = parse_workflow_value(&workflow, ".github/workflows/test.yml");
    let triggers = CompiledTriggers::for_event(&model, "push").unwrap();
    let local_actions =
        super::super::super::local_actions::LocalActionCatalog::non_docker(BTreeSet::new());
    let context = ScanContext {
        scripts: None,
        references: None,
        workflows: Default::default(),
        tracked: &tracked,
        visible_paths: BTreeSet::from([".".to_string()]),
        project_source_inputs: &source_inputs,
        local_actions: &local_actions,
    };
    let inputs = direct_inputs(
        None,
        &GithubEventContext::with_ref("push", GithubRef::Unknown),
    )
    .unwrap();
    let inputs = inputs_with_matrix_values(&inputs, &Default::default(), MatrixState::Dynamic);
    let environment = EnvironmentState::default()
        .with_runner_os(super::super::super::runtime::runner_os(&job, &inputs));
    scan_job_steps(
        &job,
        &triggers,
        &inputs,
        &environment,
        Some(".".to_string()),
        None,
        &context,
    )
}

#[test]
fn correlated_retry_or_gates_credit_enforcing_attempts_and_reject_skippable_twins() {
    let two_attempt = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: a, continue-on-error: true, run: pnpm install}\n  - {id: b, if: steps.a.outcome == 'failure', run: pnpm install}\n  - if: steps.a.outcome == 'success' || steps.b.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(!two_attempt.failed && !two_attempt.indeterminate);
    assert!(two_attempt.projects.contains("app/tsconfig.json"));

    let three_attempt = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: first, continue-on-error: true, uses: actions/checkout@v7}\n  - {id: second, if: steps.first.outcome != 'success', continue-on-error: true, uses: actions/checkout@v7}\n  - {id: third, if: steps.first.outcome != 'success' && steps.second.outcome != 'success', uses: actions/checkout@v7}\n  - if: steps.first.outcome == 'success' || steps.second.outcome == 'success' || steps.third.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(!three_attempt.failed && !three_attempt.indeterminate);
    assert!(three_attempt.projects.contains("app/tsconfig.json"));

    let both_tolerated = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: first, continue-on-error: true, uses: actions/checkout@v7}\n  - {id: second, if: steps.first.outcome != 'success', continue-on-error: true, uses: actions/checkout@v7}\n  - if: steps.first.outcome == 'success' || steps.second.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(both_tolerated.projects.is_empty());

    let missing_third = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: first, continue-on-error: true, uses: actions/checkout@v7}\n  - {id: second, if: steps.first.outcome != 'success', continue-on-error: true, uses: actions/checkout@v7}\n  - {id: third, if: steps.first.outcome != 'success' && steps.second.outcome != 'success', uses: actions/checkout@v7}\n  - if: steps.first.outcome == 'success' || steps.second.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(missing_third.projects.is_empty());
}

#[test]
fn true_unknown_mix_and_multi_group_merge_preserve_correlated_semantics() {
    let direct_step: Value = serde_yaml::from_str("if: github.event.flag").unwrap();
    let ev = direct_inputs(
        None,
        &GithubEventContext::with_ref("push", GithubRef::Unknown),
    )
    .unwrap();
    let resolution = super::outcome_condition::resolve_step_condition(
        &direct_step,
        &ev,
        &EnvironmentState::default(),
        &StepOutcomes::default(),
        StaticBool::True,
    );
    assert!(matches!(
        resolution.outcome,
        super::outcome_condition::StepConditionOutcome::DynamicUnknown
    ));

    let true_unknown = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: first, continue-on-error: true, uses: actions/checkout@v7}\n  - if: steps.first.outcome == 'success' || github.event.flag\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(!true_unknown.failed && !true_unknown.indeterminate);
    assert!(true_unknown.projects.contains("app/tsconfig.json"));

    let merged = scan_tracked(
        "runs-on: ubuntu-latest\nsteps:\n  - {id: a, continue-on-error: true, run: ./a.sh}\n  - {id: b, continue-on-error: true, run: ./b.sh}\n  - {id: c, if: steps.a.outcome == 'failure' && steps.b.outcome == 'failure', uses: actions/cache@v4}\n  - if: steps.a.outcome == 'success' || steps.b.outcome == 'success' || steps.c.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json",
        &["app/tsconfig.json"],
    );
    assert!(!merged.failed && !merged.indeterminate);
    assert!(merged.projects.contains("app/tsconfig.json"));
}

#[test]
fn overflowing_group_withholds_dependent_credit_without_affecting_unrelated_group() {
    let mut yaml = String::from("runs-on: ubuntu-latest\nsteps:\n");
    for i in 0..6 {
        yaml.push_str(&format!(
            "  - {{id: s{i}, continue-on-error: true, uses: actions/cache@v4}}\n"
        ));
    }
    let expr = (0..6)
        .map(|i| format!("steps.s{i}.outcome == 'failure'"))
        .collect::<Vec<_>>()
        .join(" && ");
    yaml.push_str(&format!(
        "  - {{id: overflowed, if: \"{expr}\", uses: actions/cache@v4}}\n"
    ));
    yaml.push_str(
        "  - if: steps.overflowed.outcome != 'never'\n    run: tsc --noEmit -p gated/tsconfig.json\n",
    );
    yaml.push_str(
        "  - {id: u1, continue-on-error: true, run: ./u1.sh}\n  - {id: u2, if: steps.u1.outcome == 'failure', run: ./u2.sh}\n  - if: steps.u1.outcome == 'success' || steps.u2.outcome == 'success'\n    run: tsc --noEmit -p app/tsconfig.json\n",
    );
    let result = scan_tracked(&yaml, &["app/tsconfig.json", "gated/tsconfig.json"]);
    assert!(result.projects.contains("app/tsconfig.json"));
    assert!(!result.projects.contains("gated/tsconfig.json"));
}
