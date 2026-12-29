use super::*;

fn selected_projects(parsed: &ParsedWorkflowSet, tracked: &[&str]) -> BTreeSet<String> {
    let tracked = tracked
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    let project_inputs = tracked
        .iter()
        .map(|project| (project.clone(), BTreeSet::from([project.clone()])))
        .collect();

    collect_ci_projects_with_stats(parsed, &tracked, &project_inputs).0
}

fn owned(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(ToString::to_string).collect()
}

#[test]
fn exact_ref_name_is_forwarded_to_reusable_workflow_conditions() {
    let parsed = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on:\n  push:\n    branches: [main]\njobs:\n  direct-matching:\n    if: github.ref_name == 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-matching/tsconfig.json\n  direct-mismatching:\n    if: github.ref_name != 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-mismatching/tsconfig.json\n  checks:\n    uses: ./.github/workflows/callee.yml\n    with:\n      branch: '${{ github.ref_name }}'\n",
            ),
            document(
                ".github/workflows/callee.yml",
                "on:\n  workflow_call:\n    inputs:\n      branch: {type: string, required: true}\njobs:\n  matching:\n    if: inputs.branch == 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project matching/tsconfig.json\n  mismatching:\n    if: inputs.branch != 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project mismatching/tsconfig.json\n",
            ),
        ],
    };
    assert_eq!(
        selected_projects(
            &parsed,
            &[
                "direct-matching/tsconfig.json",
                "direct-mismatching/tsconfig.json",
                "matching/tsconfig.json",
                "mismatching/tsconfig.json",
            ],
        ),
        owned(&["direct-matching/tsconfig.json", "matching/tsconfig.json"]),
    );
}

#[test]
fn exact_pull_request_event_base_ref_reaches_direct_and_reusable_conditions() {
    let parsed = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on:\n  pull_request:\n    types: [synchronize]\n    branches: [main]\njobs:\n  direct-matching:\n    if: github.event.pull_request.base.ref == 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-matching/tsconfig.json\n  direct-mismatching:\n    if: github.event.pull_request.base.ref != 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-mismatching/tsconfig.json\n  checks:\n    uses: ./.github/workflows/callee.yml\n    with:\n      branch: '${{ github.event.pull_request.base.ref }}'\n",
            ),
            document(
                ".github/workflows/callee.yml",
                "on:\n  workflow_call:\n    inputs:\n      branch: {type: string, required: true}\njobs:\n  matching:\n    if: inputs.branch == 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project matching/tsconfig.json\n  mismatching:\n    if: inputs.branch != 'main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project mismatching/tsconfig.json\n",
            ),
        ],
    };
    assert_eq!(
        selected_projects(
            &parsed,
            &[
                "direct-matching/tsconfig.json",
                "direct-mismatching/tsconfig.json",
                "matching/tsconfig.json",
                "mismatching/tsconfig.json",
            ],
        ),
        owned(&["direct-matching/tsconfig.json", "matching/tsconfig.json"]),
    );
}

#[test]
fn pull_request_merge_refs_report_branch_type_to_conditions() {
    let parsed = ParsedWorkflowSet {
        documents: vec![document(
            ".github/workflows/pull-request.yml",
            "on:\n  pull_request:\n    types: [synchronize]\n    branches: [main]\njobs:\n  branch:\n    if: github.ref_type == 'branch'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project branch/tsconfig.json\n  nonbranch:\n    if: github.ref_type != 'branch'\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project nonbranch/tsconfig.json\n",
        )],
    };
    assert_eq!(
        selected_projects(
            &parsed,
            &["branch/tsconfig.json", "nonbranch/tsconfig.json"]
        ),
        owned(&["branch/tsconfig.json"]),
    );
}

#[test]
fn non_pull_request_base_ref_is_the_empty_string() {
    let parsed = ParsedWorkflowSet {
        documents: vec![
            document(
                ".github/workflows/caller.yml",
                "on: push\njobs:\n  direct-empty:\n    if: github.base_ref == ''\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-empty/tsconfig.json\n  direct-nonempty:\n    if: github.base_ref != ''\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project direct-nonempty/tsconfig.json\n  checks:\n    uses: ./.github/workflows/callee.yml\n    with:\n      branch: '${{ github.base_ref }}'\n",
            ),
            document(
                ".github/workflows/callee.yml",
                "on:\n  workflow_call:\n    inputs:\n      branch: {type: string, required: true}\njobs:\n  empty:\n    if: inputs.branch == ''\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project empty/tsconfig.json\n  nonempty:\n    if: inputs.branch != ''\n    runs-on: ubuntu-latest\n    steps:\n      - run: tsc --noEmit --project nonempty/tsconfig.json\n",
            ),
        ],
    };
    assert_eq!(
        selected_projects(
            &parsed,
            &[
                "direct-empty/tsconfig.json",
                "direct-nonempty/tsconfig.json",
                "empty/tsconfig.json",
                "nonempty/tsconfig.json",
            ],
        ),
        owned(&["direct-empty/tsconfig.json", "empty/tsconfig.json"]),
    );
}
