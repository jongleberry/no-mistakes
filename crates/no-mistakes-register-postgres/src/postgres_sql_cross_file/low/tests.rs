use super::*;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;

use std::{path::PathBuf, sync::Arc};

#[test]
fn low_missing_prepared_facts_fail_but_unselected_parser_recovery_has_no_sql_proof() {
    crate::tests::install_for_test();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/effort-low");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let rule_id = "postgres-no-unbounded-sql-identifier";
    let application = config.rule_applications(rule_id)[0];
    let path = root.join("src/query.ts");
    let mut facts = {
        let mut __init = CheckFactMap::default();
        __init.files = vec![path.clone()];
        __init
    };
    assert!(check(&root, &config, application, 0, &facts, rule_id)
        .unwrap_err()
        .to_string()
        .contains("prepared facts are missing"));
    facts
        .ts
        .insert(path.clone(), Arc::new(CheckFileFacts::default()));
    assert!(check(&root, &config, application, 0, &facts, rule_id)
        .unwrap_err()
        .to_string()
        .contains("syntax projection is missing"));
    facts.ts.insert(
        path,
        Arc::new({
            let mut __init = CheckFileFacts::default();
            __init.parse_error = Some("unrecoverable syntax".into());
            __init
        }),
    );
    assert!(check(&root, &config, application, 0, &facts, rule_id)
        .unwrap()
        .is_empty());
}

#[test]
fn low_check_rejects_option_glob_and_policy_failures_before_files() {
    crate::tests::install_for_test();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/effort-low");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let rule_id = "postgres-no-unbounded-sql-identifier";
    let base = config.rule_applications(rule_id)[0].clone();
    let facts = CheckFactMap::default();
    for (name, expected) in [
        ("include-number.yml", "invalid options"),
        ("exclude-bad-glob.yml", "exclude"),
        ("unanalyzable-number.yml", "unanalyzable"),
    ] {
        let mut application = base.clone();
        application.resolved_analysis = None;
        application.options = saved_options(name);
        let error = check(&root, &config, &application, 0, &facts, rule_id)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
    let mut application = base;
    application.include = vec!["[".into()];
    let error = check(&root, &config, &application, 0, &facts, rule_id)
        .unwrap_err()
        .to_string();
    assert!(error.contains("include"), "{error}");
}

fn saved_options(name: &str) -> no_mistakes_core::config::v2::schema::RuleOptions {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/coverage-options",
        )
        .join(name);
    serde_yaml::from_reader(std::fs::File::open(path).unwrap()).unwrap()
}
