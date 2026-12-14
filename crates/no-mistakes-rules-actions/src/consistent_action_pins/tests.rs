use super::*;
use crate::yaml_document::Document;
use std::path::Path;

const SHA_A: &str = "1111111111111111111111111111111111111111";
const SHA_B: &str = "2222222222222222222222222222222222222222";
const SHA_C: &str = "3333333333333333333333333333333333333333";

fn collect(file: &str, yaml: &str) -> FileCollection {
    let (doc, incomplete_line) = Document::parse_with_comments(yaml);
    collect_parsed_yaml(ParsedYamlInput {
        path: Path::new(file),
        root: Path::new("."),
        file,
        doc: &doc,
        incomplete_line,
        recovery: None,
        content: yaml,
    })
}

#[test]
fn parses_action_pins_and_excludes_local_docker_and_tags() {
    assert_eq!(
        parse_action_pin(&format!("Actions/Setup-Node@{SHA_A}")),
        Some(("actions/setup-node".to_string(), SHA_A.to_string()))
    );
    assert_eq!(
        parse_action_pin(&format!("Org/Repo/sub/Action@{SHA_A}")),
        Some(("org/repo/sub/Action".to_string(), SHA_A.to_string()))
    );
    for ignored in [
        "./.github/actions/setup",
        "../shared/action",
        "docker://alpine:3.20",
        "docker://ghcr.io/org/image@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "actions/checkout@v4",
        "actions/checkout@main",
        &format!("actions/checkout@{}", &SHA_A[..39]),
        &format!("invalid-without-slash@{SHA_A}"),
        &format!("actions//checkout@{SHA_A}"),
        &format!("actions/${{{{ matrix.action }}}}@{SHA_A}"),
    ] {
        assert_eq!(parse_action_pin(ignored), None, "should ignore {ignored}");
    }
}

#[test]
fn recommends_highest_version_comment_across_workflow_and_composite_action() {
    let workflow = format!(
        "jobs:\n  build:\n    steps:\n      - uses: actions/setup-node@{SHA_B} # v4.2.0\n      - uses: ./local-action\n      - uses: docker://alpine:3.20\n"
    );
    let composite = format!(
        "runs:\n  using: composite\n  steps:\n    - uses: actions/setup-node@{SHA_A} # v4.1.0\n"
    );
    let mut pins = collect(".github/workflows/ci.yml", &workflow).pins;
    pins.extend(collect(".github/actions/setup/action.yml", &composite).pins);
    let findings = evaluate_pins(pins);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/actions/setup/action.yml");
    assert_eq!(findings[0].line, 4);
    assert!(findings[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
    assert!(findings[0]
        .message
        .contains("highest version comment `# v4.2.0`"));
    assert!(findings[0].message.contains(".github/workflows/ci.yml:4"));
    assert!(findings[0].message.contains(SHA_A));
}

#[test]
fn recommends_most_frequent_when_version_comments_tie_or_are_absent() {
    let wf_one = format!(
        "jobs:\n  a:\n    steps:\n      - uses: actions/setup-node@{SHA_A} # v4\n      - uses: actions/checkout@{SHA_B}\n"
    );
    let wf_two = format!(
        "jobs:\n  b:\n    steps:\n      - uses: actions/setup-node@{SHA_B} # v4\n      - uses: actions/checkout@{SHA_A}\n"
    );
    let wf_three = format!(
        "jobs:\n  c:\n    steps:\n      - uses: actions/setup-node@{SHA_B} # v4\n      - uses: actions/checkout@{SHA_B}\n"
    );
    let mut pins = collect(".github/workflows/a.yml", &wf_one).pins;
    pins.extend(collect(".github/workflows/b.yml", &wf_two).pins);
    pins.extend(collect(".github/workflows/c.yml", &wf_three).pins);
    let findings = evaluate_pins(pins);
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].file, ".github/workflows/a.yml");
    assert!(findings[0].message.contains("most frequent: 2 of 3 pins"));
    assert!(findings[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
    assert_eq!(findings[1].file, ".github/workflows/b.yml");
    assert!(findings[1].message.contains("most frequent: 2 of 3 pins"));
    assert!(findings[1]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
}

#[test]
fn handles_three_shas_semver_prerelease_and_numeric_versions() {
    let wf = format!(
        "jobs:\n  build:\n    steps:\n      - uses: actions/setup-node@{SHA_A} # v10.0.0-rc.1\n      - uses: actions/setup-node@{SHA_B} # v10.0.0\n      - uses: actions/setup-node@{SHA_C} # v9.9.9\n"
    );
    let findings = evaluate_pins(collect(".github/workflows/ci.yml", &wf).pins);
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].line, 4);
    assert_eq!(findings[1].line, 6);
    assert!(findings[0].message.contains("pinned to 3 different SHAs"));
    assert!(findings[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
    assert!(findings[0]
        .message
        .contains("highest version comment `# v10.0.0`"));
}

#[test]
fn passes_when_all_pins_match_and_ignores_non_sha_refs() {
    let wf = format!(
        "jobs:\n  build:\n    steps:\n      - uses: actions/setup-node@{SHA_A} # v4\n      - uses: actions/checkout@v4\n"
    );
    let composite = format!(
        "runs:\n  using: composite\n  steps:\n    - uses: actions/setup-node@{SHA_A} # v4\n"
    );
    let mut pins = collect(".github/workflows/ci.yml", &wf).pins;
    pins.extend(collect(".github/actions/setup/action.yml", &composite).pins);
    assert!(evaluate_pins(pins).is_empty());
}

#[test]
fn handles_subpath_actions_and_job_level_reusable_workflows_separately() {
    let wf = format!(
        "jobs:\n  call-a:\n    uses: org/repo/.github/workflows/reusable.yml@{SHA_A} # v1\n  call-b:\n    uses: org/repo/.github/workflows/reusable.yml@{SHA_B} # v2\n  step-job:\n    steps:\n      - uses: org/repo/actions/a@{SHA_A} # v1\n      - uses: org/repo/actions/b@{SHA_B} # v1\n"
    );
    let findings = evaluate_pins(collect(".github/workflows/ci.yml", &wf).pins);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 3);
    assert!(findings[0]
        .message
        .contains("`org/repo/.github/workflows/reusable.yml`"));
    assert!(findings[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
}

#[test]
fn breaks_exact_ties_deterministically_by_earliest_location() {
    let wf_a = format!("jobs:\n  a:\n    steps:\n      - uses: actions/cache@{SHA_B}\n");
    let wf_b = format!("jobs:\n  b:\n    steps:\n      - uses: actions/cache@{SHA_A}\n");
    let mut pins = collect(".github/workflows/b.yml", &wf_b).pins;
    pins.extend(collect(".github/workflows/a.yml", &wf_a).pins);
    let findings = evaluate_pins(pins);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/b.yml");
    assert!(findings[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
    assert!(findings[0]
        .message
        .contains("tied on frequency; earliest pin at .github/workflows/a.yml:4"));
}

#[test]
fn distinct_flow_steps_on_one_line_each_count_once_across_aliases() {
    let yaml = include_str!("../../fixtures/consistent-action-pins/flow.yml");
    let collected = collect(".github/workflows/flow.yml", yaml);
    assert!(collected.findings.is_empty());
    assert_eq!(collected.pins.len(), 2);
    assert!(collected.pins.iter().all(|pin| pin.line == 3));
}
