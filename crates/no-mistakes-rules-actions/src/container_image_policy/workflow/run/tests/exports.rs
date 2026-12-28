// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

macro_rules! workflow_fixture {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/container-image-policy/fixture/",
            $name,
            "/.github/workflows/ci.yml"
        ))
    };
}

#[test]
fn reassignment_preserves_workflow_export() {
    let result = scan(workflow_fixture!("exported-selector"));
    assert!(result.findings.is_empty(), "{:?}", result.findings);
}

#[test]
fn exported_selectors_match_explicit_command_targets() {
    let result = scan(workflow_fixture!("selector-forms"));
    assert!(result.findings.is_empty(), "{:?}", result.findings);
}

#[test]
fn local_selectors_do_not_match_explicit_command_targets() {
    let result = scan(workflow_fixture!("local-selectors"));
    let targets: Vec<_> = result
        .findings
        .iter()
        .map(|f| f.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        ["plain", "unset", "unexport", "declare", "typeset", "auto", "eval"]
            .map(|tag| format!("redis:{tag}"))
            .each_ref()
            .map(|target| Some(target.as_str()))
    );
}

#[test]
fn parallel_container_exec_builds_do_not_exempt_host_uses() {
    let result = scan(workflow_fixture!("parallel-container"));
    assert_eq!(result.findings.len(), 1, "{:?}", result.findings);
    assert_eq!(result.findings[0].target.as_deref(), Some("redis:local"));
}
