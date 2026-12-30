fn findings(name: &str) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let base = no_mistakes_core::test_support::rule_fixture_root(super::RULE_ID);
    let base = base.parent().unwrap();
    no_mistakes_core::codebase::rules::run_check(
        &base.join("mock-boundaries/fixture"),
        Some(&base.join(format!("configs/mock-boundaries-{name}.yml"))),
        None,
    )
    .unwrap()
}

#[test]
fn automocks_keep_module_scope_initializer_calls() {
    crate::tests::ensure_installed();
    let findings = findings("initializer");
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].file.ends_with("src/initializer-module.mts"));
}

#[test]
fn automocks_keep_imported_dependency_initializer_calls() {
    crate::tests::ensure_installed();
    let findings = findings("initializer-dependency");
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].file.ends_with("src/initializer-helper.mts"));
}

#[test]
fn full_factory_replacement_skips_the_real_initializer() {
    crate::tests::ensure_installed();
    assert!(findings("initializer-factory").is_empty());
}
