// no-mistakes-disable-file test-correspondence: child module of test_flow/tests.rs covering PR 9210 review fixes
use super::run_flow_fixture;
use std::path::Path;

fn review_fixes_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/review-fixes")
        .canonicalize()
        .unwrap()
}

fn parse_incomplete_lines(incomplete: &[(Option<String>, String)], file_suffix: &str) -> Vec<u32> {
    let mut lines: Vec<u32> = incomplete
        .iter()
        .filter(|(file, _)| file.as_deref().is_some_and(|f| f.ends_with(file_suffix)))
        .map(|(_, msg)| {
            msg.strip_prefix("test on line ")
                .and_then(|rest| rest.split(':').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("expected `test on line N:` prefix, got: {msg}"))
        })
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn review_fixes_matrix_matches_under_default_and_nav_configs() {
    let root = review_fixes_root();
    for config_name in [".no-mistakes.yml", ".no-mistakes-nav.yml"] {
        let config =
            crate::config::v2::load_v2_config(&root, Some(&root.join(config_name))).unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        let for_of = parse_incomplete_lines(&incomplete, "for-of-heads.spec.mts");
        assert!(
            for_of.is_empty(),
            "{config_name}: for-of-heads matrix must stay clean, got: {incomplete:?}"
        );
        let callbacks = parse_incomplete_lines(&incomplete, "inline-callbacks.spec.mts");
        assert_eq!(
            callbacks,
            vec![6, 15, 24, 33, 42],
            "{config_name}: expected popup/page listeners and own-param navigation incomplete, route continue (line 51) clean; got: {incomplete:?}"
        );
        let helper_if: Vec<&str> = incomplete
            .iter()
            .filter(|(file, _)| {
                file.as_deref()
                    .is_some_and(|f| f.ends_with("helper-if-reason.spec.mts"))
            })
            .map(|(_, msg)| msg.as_str())
            .collect();
        assert_eq!(
            helper_if.len(),
            1,
            "{config_name}: expected one incomplete entry for helper-if-reason, got: {helper_if:?}"
        );
        assert!(
            helper_if[0].contains("inside a branch"),
            "{config_name}: expected branch failure reason, got: {helper_if:?}"
        );
        assert!(
            !helper_if[0].contains("assertion inside the helper"),
            "{config_name}: helper-if must not overwrite branch failure reason, got: {helper_if:?}"
        );
        assert!(
            findings.iter().all(|f| !f.message.contains("for-of-heads")),
            "{config_name}: unexpected findings: {findings:?}"
        );
    }
}
