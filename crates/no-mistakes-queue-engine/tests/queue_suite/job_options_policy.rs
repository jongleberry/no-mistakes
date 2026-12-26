use super::common::{analyze_project, fixture};
#[cfg(any(debug_assertions, feature = "test-instrumentation"))]
use std::path::Path;

#[test]
fn unset_job_options_add_nothing() {
    let root = fixture("job-options-unset");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report
        .check
        .iter()
        .all(|finding| finding.kind != "missing-job-option"));
    assert!(report
        .diagnostics
        .iter()
        .all(|diagnostic| !diagnostic.message.contains("job options")));
}

#[cfg(any(debug_assertions, feature = "test-instrumentation"))]
#[test]
fn each_rule_builds_its_allow_matcher_once_for_multiple_files() {
    use no_mistakes_rule_kernel::config::queues::allow_paths_test_hook::take_builds;

    for name in ["unbounded-retention", "job-state-as-record"] {
        take_builds();
        analyze_project(&fixture(name), None, &[]).unwrap();
        assert_eq!(take_builds(), 1, "{name}");
    }
}

#[cfg(any(debug_assertions, feature = "test-instrumentation"))]
#[test]
fn empty_and_disabled_allow_lists_build_no_matcher() {
    use no_mistakes_rule_kernel::config::queues::allow_paths_test_hook::take_builds;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check");
    for rule in ["queue-retention-config", "queue-job-state-config"] {
        for mode in ["default-on", "default-off"] {
            take_builds();
            analyze_project(&root.join(rule).join(mode), None, &[]).unwrap();
            assert_eq!(take_builds(), 0, "{rule}/{mode}");
        }
    }
}
