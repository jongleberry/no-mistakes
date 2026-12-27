use super::*;
use crate::codebase::rules;
use crate::test_support::entrypoints::PARITY;

#[test]
fn configured_entrypoints_keep_primary_findings_and_suppressions_identical() {
    for &(rule, standalone, prepared) in PARITY {
        for fails in [false, true] {
            let root = crate::codebase::ts_resolver::normalize_path(
                &crate::test_support::rule_fixture_root(rule).join(if fails {
                    "fail"
                } else {
                    "pass"
                }),
            );
            let config =
                crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
                    .unwrap();
            let files = discover_files(&root, &config.filesystem.skip_directories);
            assert!(!files.is_empty(), "{root:?}");
            let mut actual = standalone(&root, &config).unwrap();
            let sources = rules::source_store_for_files(&files);
            crate::test_support::registered::suppress(&root, &mut actual, &sources);
            assert_eq!(
                actual.iter().any(|finding| finding.rule == rule),
                fails,
                "{rule}: {actual:?}"
            );
            let mut expected = prepared(&root, &config, &files).unwrap();
            crate::test_support::registered::suppress(&root, &mut expected, &sources);
            assert!(actual
                .iter()
                .chain(&expected)
                .all(|finding| { finding.rule == rule || finding.rule == "unused-allow-entry" }));
            actual.retain(|finding| finding.rule == rule);
            expected.retain(|finding| finding.rule == rule);
            assert_eq!(
                serde_json::to_value(&actual).unwrap(),
                serde_json::to_value(expected).unwrap(),
                "{rule}"
            );
        }
    }
}
