use super::*;

#[test]
fn pull_request_sibling_reusable_calls_keep_coverage_when_another_call_needs_secrets() {
    let workflows = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on:\n  pull_request:\n  merge_group:\njobs:\n  detect:\n    runs-on: ubuntu-latest\n    outputs:\n      trusted: '${{ steps.check.outputs.trusted }}'\n    steps:\n      - id: check\n        run: echo trusted=true\n  static-analysis:\n    if: github.event_name == 'pull_request'\n    uses: ./.github/workflows/static-checks.yml\n  skipped-publish:\n    if: github.event_name == 'merge_group'\n    uses: ./.github/workflows/publish.yml\n    secrets:\n      token: '${{ secrets.TOKEN }}'\n  dynamic-publish:\n    needs: [detect]\n    if: needs.detect.outputs.trusted == 'true' && github.event_name == 'pull_request'\n    uses: ./.github/workflows/publish.yml\n    secrets:\n      token: '${{ secrets.TOKEN }}'\n  inherited-publish:\n    uses: ./.github/workflows/publish.yml\n    secrets: inherit\n  downstream:\n    needs: [dynamic-publish]\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p downstream/tsconfig.json\n",
            ),
            document(
                ".github/workflows/static-checks.yml",
                "on: workflow_call\njobs:\n  typecheck:\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p app/tsconfig.json\n",
            ),
            document(
                ".github/workflows/publish.yml",
                "on:\n  workflow_call:\n    secrets:\n      token: {required: true}\njobs:\n  typecheck:\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p secret-gated/tsconfig.json\n",
            ),
        ],
    };
    let tracked = BTreeSet::from([
        "app/tsconfig.json".to_string(),
        "downstream/tsconfig.json".to_string(),
        "secret-gated/tsconfig.json".to_string(),
    ]);

    assert_eq!(
        collect_ci_projects_with_stats(&workflows, &tracked, &project_inputs(&tracked)).0,
        BTreeSet::from(["app/tsconfig.json".to_string()])
    );
}

#[test]
fn omitted_required_secret_or_cyclic_callee_still_invalidates_pull_request_siblings() {
    let omitted = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on: pull_request\njobs:\n  static-analysis:\n    uses: ./.github/workflows/static-checks.yml\n  missing-binding:\n    uses: ./.github/workflows/publish.yml\n",
            ),
            document(
                ".github/workflows/static-checks.yml",
                "on: workflow_call\njobs:\n  typecheck:\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p app/tsconfig.json\n",
            ),
            document(
                ".github/workflows/publish.yml",
                "on:\n  workflow_call:\n    secrets:\n      token: {required: true}\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo publish\n",
            ),
        ],
    };
    let cyclic = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on: pull_request\njobs:\n  static-analysis:\n    uses: ./.github/workflows/static-checks.yml\n  cyclic:\n    uses: ./.github/workflows/cycle-a.yml\n    secrets: inherit\n",
            ),
            document(
                ".github/workflows/static-checks.yml",
                "on: workflow_call\njobs:\n  typecheck:\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p app/tsconfig.json\n",
            ),
            document(
                ".github/workflows/cycle-a.yml",
                "on:\n  workflow_call:\n    secrets:\n      token: {required: true}\njobs:\n  next:\n    uses: ./.github/workflows/cycle-b.yml\n    secrets: inherit\n",
            ),
            document(
                ".github/workflows/cycle-b.yml",
                "on:\n  workflow_call:\n    secrets:\n      token: {required: true}\njobs:\n  next:\n    uses: ./.github/workflows/cycle-a.yml\n    secrets: inherit\n",
            ),
        ],
    };
    let tracked = BTreeSet::from(["app/tsconfig.json".to_string()]);

    assert!(
        collect_ci_projects_with_stats(&omitted, &tracked, &project_inputs(&tracked))
            .0
            .is_empty()
    );
    assert!(
        collect_ci_projects_with_stats(&cyclic, &tracked, &project_inputs(&tracked))
            .0
            .is_empty()
    );
}

#[test]
fn unavailable_secret_call_and_failure_handler_do_not_publish_success_to_needs() {
    let workflows = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on: pull_request\njobs:\n  static-analysis:\n    uses: ./.github/workflows/static-checks.yml\n  publish:\n    uses: ./.github/workflows/publish.yml\n    secrets:\n      token: '${{ secrets.TOKEN }}'\n  after-publish-success:\n    needs: [publish]\n    if: \"${{ always() && needs.publish.result == 'success' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p after-publish-success/tsconfig.json\n  failing-setup:\n    runs-on: ubuntu-latest\n    steps:\n      - run: exit 1\n  failure-handler-call:\n    needs: [failing-setup]\n    if: failure()\n    uses: ./.github/workflows/publish.yml\n    secrets: inherit\n  after-handler-success:\n    needs: [failure-handler-call]\n    if: \"${{ always() && needs.failure-handler-call.result == 'success' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p after-handler-success/tsconfig.json\n",
            ),
            document(
                ".github/workflows/static-checks.yml",
                "on: workflow_call\njobs:\n  typecheck:\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p app/tsconfig.json\n",
            ),
            document(
                ".github/workflows/publish.yml",
                "on:\n  workflow_call:\n    secrets:\n      token: {required: true}\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: 'true'\n",
            ),
        ],
    };
    let tracked = BTreeSet::from([
        "after-handler-success/tsconfig.json".to_string(),
        "after-publish-success/tsconfig.json".to_string(),
        "app/tsconfig.json".to_string(),
    ]);

    assert_eq!(
        collect_ci_projects_with_stats(&workflows, &tracked, &project_inputs(&tracked)).0,
        BTreeSet::from(["app/tsconfig.json".to_string()])
    );
}

#[test]
fn successful_recovery_job_after_failed_need_publishes_success_when_guard_is_dynamic_on_success() {
    let workflows = ParsedWorkflowSet {
        documents: vec![document(
            ".github/workflows/recovery.yml",
            "on: push\njobs:\n  setup:\n    runs-on: ubuntu-latest\n    steps:\n      - run: exit 1\n  recover:\n    needs: [setup]\n    if: \"${{ failure() || vars.RUN_RECOVERY == 'true' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: 'true'\n  after-recover:\n    needs: [recover]\n    if: \"${{ always() && needs.recover.result == 'success' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p recovered/tsconfig.json\n",
        )],
    };
    let tracked = BTreeSet::from(["recovered/tsconfig.json".to_string()]);

    assert_eq!(
        collect_ci_projects_with_stats(&workflows, &tracked, &project_inputs(&tracked)).0,
        tracked
    );
}

#[test]
fn dynamically_guarded_job_after_skipped_need_keeps_callee_indeterminate() {
    let workflows = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on: push\njobs:\n  call:\n    uses: ./.github/workflows/callee.yml\n  typecheck:\n    needs: [call]\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p blocked/tsconfig.json\n",
            ),
            document(
                ".github/workflows/callee.yml",
                "on: workflow_call\njobs:\n  skipped:\n    if: false\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo skipped\n  dynamic-after-skip:\n    needs: [skipped]\n    if: \"${{ always() && vars.RUN_CHECK == 'true' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: exit 1\n",
            ),
        ],
    };
    let tracked = BTreeSet::from(["blocked/tsconfig.json".to_string()]);

    assert!(
        collect_ci_projects_with_stats(&workflows, &tracked, &project_inputs(&tracked))
            .0
            .is_empty()
    );
}

#[test]
fn indeterminate_step_job_does_not_publish_success_to_needs_result() {
    let workflows = ParsedWorkflowSet {
        documents: vec![document(
            ".github/workflows/indeterminate-step.yml",
            "on: push\njobs:\n  setup:\n    runs-on: ubuntu-latest\n    steps:\n      - run: 'echo ready=true >> \"$GITHUB_OUTPUT\"'\n  after-success:\n    needs: [setup]\n    if: \"${{ always() && needs.setup.result == 'success' }}\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit -p gated/tsconfig.json\n",
        )],
    };
    let tracked = BTreeSet::from(["gated/tsconfig.json".to_string()]);

    assert!(
        collect_ci_projects_with_stats(&workflows, &tracked, &project_inputs(&tracked))
            .0
            .is_empty()
    );
}
