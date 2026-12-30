use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};

fn fixture(twin: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/complexity/fixture/utf16-disable")
            .join(twin),
    )
}

fn config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("{srcMax: 1}").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn utf16_disable_file_comment_suppresses_standalone_read_failure() {
    for twin in ["utf16le", "utf16be"] {
        let root = fixture(twin);
        let files = vec![root.join("OtherRulesDisabled.cs")];
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        let findings = check_with_files_and_sources(&root, &config(), &files, &sources).unwrap();
        assert!(findings.is_empty(), "{twin}: {findings:?}");
        assert_eq!(sources.physical_read_count(), 1, "{twin}");

        let deferred = check_with_files_sources_and_deferred_suppression(
            &root,
            &config(),
            &files,
            &sources,
            true,
        )
        .unwrap();
        assert_eq!(deferred.len(), 1, "{twin}: {deferred:?}");
        assert_eq!(
            deferred[0].target.as_deref(),
            Some("unanalyzable"),
            "{twin}"
        );
    }
}
