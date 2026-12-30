use no_mistakes_core::codebase::rules::{run_filesystem_rules, CSHARP_MAX_LINES_PER_FILE};
use std::path::PathBuf;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_quality_for_tests(&crate::RULES);
}

#[test]
fn run_filesystem_rules_execute_enabled_rules() {
    ensure_installed();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csharp-max-lines-per-file/fixture/fail");
    let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.rule == CSHARP_MAX_LINES_PER_FILE));
}
