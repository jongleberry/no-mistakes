use super::scopes::{selector_skipped_paths, FileCommentScope};
use super::selector_exclusions::SelectorExclusions;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn owns_one_copy_of_each_distinct_nonempty_selector_set() {
    let first = PathBuf::from("first.ts");
    let path_storage = first.as_os_str().as_encoded_bytes().as_ptr();
    let duplicate = String::from("postgres-no-offset");
    fn scope(rules: [&str; 2]) -> FileCommentScope<'_> {
        FileCommentScope {
            selector_skipped: rules.into_iter().collect(),
            ..Default::default()
        }
    }
    let paths = selector_skipped_paths(
        [
            (
                first,
                scope(["postgres-no-offset", "postgres-explicit-columns"]),
            ),
            (
                "second.ts".into(),
                scope(["postgres-explicit-columns", &duplicate]),
            ),
            (
                "other.ts".into(),
                scope(["postgres-no-offset", "postgres-lock-reason"]),
            ),
            ("empty.ts".into(), FileCommentScope::default()),
        ]
        .into(),
    );
    drop(duplicate);

    assert_eq!(paths.len(), 3);
    let (path, rules) = paths.get_key_value(Path::new("first.ts")).unwrap();
    assert_eq!(path.as_os_str().as_encoded_bytes().as_ptr(), path_storage);
    assert!(Arc::ptr_eq(rules, &paths[Path::new("second.ts")]));
    assert!(rules.contains("postgres-no-offset"));
    assert!(rules.contains("postgres-explicit-columns"));
    let different = &paths[Path::new("other.ts")];
    assert!(!Arc::ptr_eq(rules, different));
    assert!(different.contains("postgres-lock-reason"));
    assert!(!different.contains("postgres-explicit-columns"));
}

#[test]
fn filtered_repository_only_audits_reopened_paths_outside_its_normal_scope() {
    use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};
    let root = super::tests::root();
    let paths = [
        root.join("a.ts"),
        root.join("b.ts"),
        root.join("missing.ts"),
    ];
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: "postgres-no-offset".into(),
            scope: Some(RuleScope::Repository),
            enabled: false,
            selector_skipped: true,
            include: vec!["*.ts".into()],
            exclude: vec!["b.ts".into()],
            ..RuleDef::default()
        }],
        ..NoMistakesConfig::default()
    };
    let mut exclusions = SelectorExclusions::default();
    exclusions.rules.insert("postgres-no-offset");
    let scopes = super::scopes::comment_scopes(
        &root,
        &config,
        &paths[..2],
        &paths,
        crate::codebase::rules::selected_rule_files,
        None,
        &exclusions,
    )
    .unwrap();
    assert_eq!(scopes.len(), 2);
    assert!(scopes[&paths[0]]
        .selector_skipped
        .contains("postgres-no-offset"));
    assert!(!scopes[&paths[0]].unknown_only);
    assert!(scopes[&paths[2]].unknown_only);
    assert!(scopes[&paths[2]].selector_skipped.is_empty());
}
