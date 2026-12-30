#[test]
fn check_application_rejects_bad_options_and_visit_failures() {
    crate::tests::install_for_test();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/effort-low");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let rule_id = "postgres-no-unbounded-sql-identifier";
    let base = config.rule_applications(rule_id)[0].clone();
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        root.clone(),
        Default::default(),
        Default::default(),
    );
    let facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    fn visit(
        _: &std::path::Path,
        _: &super::CompiledOptions,
        _: &super::DepGraph,
        _: &super::CheckFactMap,
    ) -> super::Result<Vec<super::RuleFinding>> {
        anyhow::bail!("blocked visit")
    }
    let mut application = base.clone();
    application.options = saved_options("include-number.yml");
    let error =
        super::check_application(&root, &config, &application, &graph, &facts, rule_id, visit)
            .unwrap_err()
            .to_string();
    assert!(error.contains("invalid options"), "{error}");
    let mut application = base.clone();
    application.options = saved_options("exclude-bad-glob.yml");
    let error =
        super::check_application(&root, &config, &application, &graph, &facts, rule_id, visit)
            .unwrap_err()
            .to_string();
    assert!(error.contains("exclude"), "{error}");
    let error = super::check_application(&root, &config, &base, &graph, &facts, rule_id, visit)
        .unwrap_err()
        .to_string();
    assert!(error.contains("blocked visit"), "{error}");
}

fn saved_options(name: &str) -> no_mistakes_core::config::v2::schema::RuleOptions {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/coverage-options",
        )
        .join(name);
    serde_yaml::from_reader(std::fs::File::open(path).unwrap()).unwrap()
}
