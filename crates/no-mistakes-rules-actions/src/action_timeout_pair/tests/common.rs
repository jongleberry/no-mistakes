use super::super::{compile_options, scan, CompiledOptions, Options, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(super) const OPTIONS: &str = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
stepTimeoutMinutes: 2
nestedInput: action-timeout-s
nestedTimeoutSeconds: 90
forbidNestedInComposite: true
"#;

pub(super) fn parsed(rel: &str, source: &str, yaml: &str) -> Vec<RuleFinding> {
    let opts = compile_options(serde_yaml::from_str(yaml).unwrap());
    let value = serde_yaml::from_str(source).unwrap();
    scan::check_parsed(rel, rel, source, &value, &opts).findings
}

pub(super) fn lines_of(source: &str, needle: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(needle))
        .map(|(index, _)| index + 1)
        .collect()
}

pub(super) fn deadline_options(nested_below: bool, unanalyzable: Unanalyzable) -> CompiledOptions {
    let opts = Options {
        uses: vec!["example/deadline-action@".to_string()],
        nested_input: "timeout-seconds".to_string(),
        nested_below_step_timeout: nested_below,
        ..Default::default()
    };
    let mut compiled = compile_options(opts);
    compiled.unanalyzable = unanalyzable;
    compiled
}

pub(super) fn deadline_fixture_source() -> (PathBuf, String, serde_yaml::Value) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-action-timeout-pair/fixture/deadline");
    let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let value: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
    (root, source, value)
}

pub(super) fn rule_id() -> &'static str {
    RULE_ID
}
