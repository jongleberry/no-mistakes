use super::*;
use std::path::{Path, PathBuf};

#[test]
fn preserves_each_non_cycle_occurrence_in_a_diamond_extends_graph() {
    let root = no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/structured-config-policy/ancestor-override-subset"),
    );
    let nested = root.join("diamond/nested/.oxlintrc.json");

    let sources = crate::structured_config_policy::fixtures::Fixtures;
    let source =
        no_mistakes_rule_kernel::source_access::read_language_source(&sources, &nested).unwrap();
    let value =
        no_mistakes_workflow_topology::structured_value::parse_structured_value(&nested, &source)
            .unwrap();
    let assertion = ValueAssertion::default();
    let keys = Keys::from_assertion(&assertion);
    let mut result = ClassifiedInputFindings::default();
    let mut parsed_ancestors = ParsedAncestorCache::default();
    let mut walk = Walk {
        root: &root,
        nested_rel: "diamond/nested/.oxlintrc.json",
        sources: &sources,
        assertion: &assertion,
        keys: &keys,
        stack: vec![nested.clone()],
        occurrences: 0,
        max_occurrences: MAX_EXTENDS_OCCURRENCES,
        traversal_exhausted: false,
        parsed_ancestors: &mut parsed_ancestors,
        ancestors: Vec::new(),
        result: &mut result,
    };
    walk.visit(&nested, &value);
    assert!(
        walk.result.findings.is_empty(),
        "{:?}",
        walk.result.findings
    );
    assert_eq!(
        walk.ancestors
            .iter()
            .map(|ancestor| ancestor.rel.as_str())
            .collect::<Vec<_>>(),
        vec![
            "diamond/shared.json",
            "diamond/left.json",
            "diamond/shared.json",
            "diamond/right.json",
        ],
    );
    assert!(walk
        .parsed_ancestors
        .values
        .contains_key(&root.join("diamond/shared.json")));
}

#[test]
fn follow_skips_package_specifiers_and_reports_cycles() {
    let root_buf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/structured-config-policy/fixture")
        .canonicalize()
        .unwrap();
    let root = root_buf.as_path();
    let app = root.join("app.yml");

    let sources = crate::structured_config_policy::fixtures::Fixtures;
    let assertion = ValueAssertion::default();
    let keys = Keys::from_assertion(&assertion);
    let mut result = ClassifiedInputFindings::default();
    let mut parsed_ancestors = ParsedAncestorCache::default();
    let mut walk = Walk {
        root,
        nested_rel: ".oxlintrc.json",
        sources: &sources,
        assertion: &assertion,
        keys: &keys,
        stack: vec![app],
        occurrences: 0,
        max_occurrences: MAX_EXTENDS_OCCURRENCES,
        traversal_exhausted: false,
        parsed_ancestors: &mut parsed_ancestors,
        ancestors: Vec::new(),
        result: &mut result,
    };

    walk.follow(root, "@scope/config");
    assert!(
        walk.result.findings.is_empty(),
        "{:?}",
        walk.result.findings
    );
    walk.traversal_exhausted = true;
    walk.follow(root, "./app.yml");
    assert!(
        walk.result.findings.is_empty(),
        "{:?}",
        walk.result.findings
    );
    walk.traversal_exhausted = false;
    walk.follow(root, "./app.yml");
    assert!(
        walk.result
            .findings
            .iter()
            .any(|finding| finding.message.contains("cycle")),
        "{:?}",
        walk.result.findings
    );
    walk.follow(root, "./invalid.yml");
    assert!(
        walk.result
            .findings
            .iter()
            .any(|finding| finding.message.contains("invalid.yml")),
        "{:?}",
        walk.result.findings
    );
    walk.visit(
        root,
        &serde_yaml::from_str("extends: 1").expect("invalid extends fixture"),
    );
    assert!(
        walk.result
            .findings
            .iter()
            .any(|finding| finding.message.contains("extends")),
        "{:?}",
        walk.result.findings
    );
}
