use crate::codebase::rules::source_store_for_files;
use no_mistakes_register_quality::ts_graph::finite_set_consistency::prepared::PreparedInputs;
use no_mistakes_rule_kernel::finite_set::SetSpec;
use no_mistakes_rules_quality::finite_set_consistency::extract;
use std::path::PathBuf;

#[test]
fn yaml_selectors_share_one_source_session_parse() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/options-audit/fixture/finite-shared-yaml");
    let paths = vec![root.join("values.yml")];
    let sources = source_store_for_files(&paths);
    let mut expected = None;
    for (kind, key) in [
        ("yaml-sequence", "values"),
        ("yaml-string-selector", "values.[]"),
    ] {
        let spec = SetSpec {
            name: "values".into(),
            file: "values.yml".into(),
            kind: kind.into(),
            key: key.into(),
            ..Default::default()
        };
        let extracted = extract::extract_set_with_sources(
            &root,
            &spec,
            &paths,
            &[],
            &PreparedInputs {
                sources: &sources,
                facts: None,
            },
        )
        .unwrap();
        assert_eq!(extracted.values.len(), 2);
        if let Some(expected) = &expected {
            assert_eq!(expected, &extracted.values);
        }
        expected = Some(extracted.values);
    }
    assert_eq!(sources.yaml_parse_count(), 1);
}

#[test]
fn json_selectors_share_one_source_session_json_parse() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/finite-set-consistency/sources");
    let paths = vec![root.join("data-long-key.json")];
    let sources = source_store_for_files(&paths);
    let mut expected = None;
    for (kind, key) in [
        ("yaml-sequence", "items"),
        ("yaml-string-selector", "items.[]"),
    ] {
        let spec = SetSpec {
            name: "items".into(),
            file: "data-long-key.json".into(),
            kind: kind.into(),
            key: key.into(),
            ..Default::default()
        };
        let extracted = extract::extract_set_with_sources(
            &root,
            &spec,
            &paths,
            &[],
            &PreparedInputs {
                sources: &sources,
                facts: None,
            },
        )
        .unwrap();
        assert_eq!(extracted.values.len(), 2);
        if let Some(expected) = &expected {
            assert_eq!(expected, &extracted.values);
        }
        expected = Some(extracted.values);
    }
    assert_eq!(sources.json_parse_count(), 1);
    assert_eq!(sources.yaml_parse_count(), 0);
}
