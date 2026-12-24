use super::*;

use std::path::Path;

#[test]
fn follow_rejects_an_extends_chain_at_the_depth_limit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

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
        stack: vec![root.to_path_buf(); MAX_EXTENDS_DEPTH],
        occurrences: 0,
        max_occurrences: MAX_EXTENDS_OCCURRENCES,
        traversal_exhausted: false,
        parsed_ancestors: &mut parsed_ancestors,
        ancestors: Vec::new(),
        result: &mut result,
    };

    walk.follow(root, "./Cargo.toml");

    assert_eq!(walk.result.findings.len(), 1);
    assert!(walk.result.findings[0].message.contains("maximum depth"));
    assert!(walk.ancestors.is_empty());
}

#[test]
fn bounds_repeated_occurrences_in_a_fanout_graph() {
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
        max_occurrences: 3,
        traversal_exhausted: false,
        parsed_ancestors: &mut parsed_ancestors,
        ancestors: Vec::new(),
        result: &mut result,
    };

    walk.visit(&nested, &value);

    assert_eq!(walk.ancestors.len(), 3);
    assert_eq!(walk.result.findings.len(), 1, "{:?}", walk.result.findings);
    assert!(walk.result.findings[0]
        .message
        .contains("maximum of 3 occurrences"));
}

#[test]
fn bounds_repeated_invalid_local_extends_attempts() {
    let root = no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/structured-config-policy/ancestor-override-subset"),
    );
    let nested = root.join("diamond/nested/.oxlintrc.json");
    let sources = crate::structured_config_policy::fixtures::Fixtures;
    let assertion = ValueAssertion::default();
    let keys = Keys::from_assertion(&assertion);

    for spec in [
        "./missing.json",
        "./.oxlintrc.json",
        "../../../../../../Cargo.toml",
    ] {
        let value: Value = serde_yaml::from_str(&format!(
            "extends: ['{spec}', '{spec}', '{spec}', '{spec}']"
        ))
        .unwrap();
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
            max_occurrences: 2,
            traversal_exhausted: false,
            parsed_ancestors: &mut parsed_ancestors,
            ancestors: Vec::new(),
            result: &mut result,
        };
        walk.visit(&nested, &value);
        assert_eq!(
            walk.result.findings.len(),
            3,
            "{spec}: {:?}",
            walk.result.findings
        );
        assert!(walk.result.findings[2]
            .message
            .contains("maximum of 2 occurrences"));
    }
}
