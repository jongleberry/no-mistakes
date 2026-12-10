use super::*;
use crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

#[test]
fn plan_union_retains_both_native_ratchet_scopes() {
    let root = Path::new("/repo");
    let config = NoMistakesConfig::default();
    let rule = RuleDef {
        rule: "postgres-no-offset".into(),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    };
    let scoped = |pattern: &str| CheckFactPlan {
        baseline_ratchet: true,
        postgres_native_ratchet_scopes: Arc::new(vec![NativeSqlRatchetScope::new(
            &rule.rule,
            &[pattern.into()],
            root,
            &config,
            &rule,
        )
        .unwrap()]),
        ..Default::default()
    };
    let shared = scoped("db/first.sql");
    let mut merged = shared.clone();
    merged.include(scoped("db/second.sql"));

    let covered = |plan: &CheckFactPlan, file| {
        plan.postgres_native_ratchet_scopes
            .iter()
            .any(|scope| scope.includes(&root.join(file), file))
    };
    assert!(covered(&merged, "db/first.sql"));
    assert!(covered(&merged, "db/second.sql"));
    assert!(!covered(&merged, "db/other.sql"));
    assert!(!covered(&shared, "db/second.sql"));
}

#[test]
fn plan_union_preserves_distinct_test_body_paths() {
    use no_mistakes_invocation::RepoPath;

    let root = Path::new("/repo");
    let first = RepoPath::resolve_os_path(root, "first.test.ts");
    let second = RepoPath::resolve_os_path(root, "second.test.ts");
    let original = CheckFactPlan {
        test_body_paths: Arc::new([first.clone()].into()),
        ..Default::default()
    };
    let mut merged = original.clone();
    merged.include(original.clone());
    assert!(Arc::ptr_eq(
        &merged.test_body_paths,
        &original.test_body_paths
    ));

    merged.include(CheckFactPlan {
        test_body_paths: Arc::new([second.clone()].into()),
        ..Default::default()
    });

    assert_eq!(*merged.test_body_paths, [first.clone(), second].into());
    assert_eq!(*original.test_body_paths, [first].into());
}
