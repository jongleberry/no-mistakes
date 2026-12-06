use super::{compile_options, Options, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) mod support {
    use super::*;

    pub(crate) const OPTIONS: &str = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
stepTimeoutMinutes: 2
nestedInput: action-timeout-s
nestedTimeoutSeconds: 90
forbidNestedInComposite: true
"#;

    pub(crate) fn parsed(rel: &str, source: &str, yaml: &str) -> Vec<RuleFinding> {
        let opts = compile_options(serde_yaml::from_str(yaml).unwrap());
        let value = serde_yaml::from_str(source).unwrap();
        super::super::scan::check_parsed(rel, rel, source, &value, &opts).findings
    }

    pub(crate) fn lines_of(source: &str, needle: &str) -> Vec<usize> {
        source
            .lines()
            .enumerate()
            .filter(|(_, line)| line.contains(needle))
            .map(|(index, _)| index + 1)
            .collect()
    }

    pub(crate) fn deadline_options(
        nested_below: bool,
        unanalyzable: Unanalyzable,
    ) -> super::super::CompiledOptions {
        let opts = Options {
            uses: vec!["example/deadline-action@".to_string()],
            nested_input: "timeout-seconds".to_string(),
            nested_below_step_timeout: nested_below,
            ..Default::default()
        };
        let mut compiled = super::super::compile_options(opts);
        compiled.unanalyzable = unanalyzable;
        compiled
    }

    pub(crate) fn deadline_fixture_source() -> (PathBuf, String, serde_yaml::Value) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-action-timeout-pair/fixture/deadline");
        let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
        let value: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
        (root, source, value)
    }
}

#[test]
fn rule_id_is_stable() {
    assert_eq!(RULE_ID, "github-actions-action-timeout-pair");
}

#[test]
fn explicit_include_replaces_defaults() {
    let opts = Options {
        include: vec!["ci/**/*.yml".to_string()],
        ..Default::default()
    };
    assert_eq!(
        compile_options(opts).include,
        vec!["ci/**/*.yml".to_string()]
    );
}
