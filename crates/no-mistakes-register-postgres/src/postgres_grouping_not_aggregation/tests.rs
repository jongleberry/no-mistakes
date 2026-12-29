use super::*;
use no_mistakes_core::codebase::postgres::prepared::PreparationError;
use std::sync::Arc;

fn load(name: &str) -> NoMistakesConfig {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/postgres-grouping-policy");
    no_mistakes_core::config::v2::load_v2_config(&root, Some(Path::new(name))).unwrap()
}

fn compile_rule(config: &NoMistakesConfig) {
    let opts: Options = config.rules[0].try_rule_options().unwrap();
    compile_options(&opts).unwrap();
}

#[test]
fn shared_and_project_policies_compile_without_changing_advisory_only_behavior() {
    crate::tests::install_for_test();
    for (name, expected) in [
        ("shared-report.yml", "advise"),
        ("report.yml", "advise"),
        ("upper-report.yml", "advise"),
        ("shared-ignore-report.yml", "advise"),
        ("canonical-ignore-report.yml", "ignore"),
        ("fail.yml", "advise"),
        ("upper-fail.yml", "advise"),
        ("canonical-report.yml", "advise"),
        ("canonical-advise.yml", "advise"),
        ("canonical-ignore.yml", "ignore"),
        ("canonical-over-fail.yml", "ignore"),
        ("shared-advise.yml", "advise"),
        ("shared-ignore.yml", "ignore"),
        ("project-fail.yml", "advise"),
        ("project-advise.yml", "advise"),
        ("project-ignore.yml", "ignore"),
    ] {
        let config = load(name);
        assert_eq!(
            config.rules[0].options["unanalyzableSql"], expected,
            "{name}"
        );
        compile_rule(&config);
        let expected_policy = if expected == "advise" {
            no_mistakes_core::config::v2::Unanalyzable::Advise
        } else {
            no_mistakes_core::config::v2::Unanalyzable::Ignore
        };
        assert_eq!(
            config
                .requested_rule_analysis(&config.rules[0])
                .unwrap()
                .unanalyzable,
            expected_policy,
            "{name}"
        );
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .unanalyzable,
            expected_policy,
            "{name}"
        );
        assert_eq!(
            no_mistakes_core::codebase::postgres::has_sql_advice(&config),
            expected == "advise",
            "{name}"
        );
    }
}

#[test]
fn grouping_unanalyzable_options_accept_default_and_normalized_ignore() {
    crate::tests::install_for_test();
    for (name, advice) in [
        ("default.yml", true),
        ("empty.yml", true),
        ("upper-ignore.yml", false),
    ] {
        let config = load(name);
        compile_rule(&config);
        assert_eq!(
            no_mistakes_core::codebase::postgres::has_sql_advice(&config),
            advice,
            "{name}"
        );
        if name == "default.yml" {
            assert!(config.rules[0].options.get("unanalyzableSql").is_none());
        }
    }
}

#[test]
fn canonical_policy_still_rejects_an_invalid_explicit_alias() {
    crate::tests::install_for_test();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/postgres-grouping-policy");
    for name in ["invalid-canonical.yml", "non-grouping-report.yml"] {
        let error = no_mistakes_core::config::v2::load_v2_config(&root, Some(Path::new(name)))
            .unwrap_err()
            .to_string();
        assert!(error.contains("invalid options.unanalyzableSql"), "{error}");
    }
}

#[test]
fn canonical_policy_rejects_the_legacy_fail_vocabulary() {
    crate::tests::install_for_test();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/postgres-grouping-policy");
    let error = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(Path::new("canonical-invalid-fail.yml")),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("invalid options.unanalyzable"), "{error}");
}

#[test]
fn prepared_read_errors_are_not_silenced_except_missing_raw_sources() {
    crate::tests::install_for_test();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/postgres-facts/grouping/fixture");
    let path = root.join("missing-source.sql");
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let opts = compile_options(&Options::default()).unwrap();
    let catalog = SchemaCatalog::default();
    let mut facts = CheckFactMap::default();
    assert!(scan_file(&root, &opts, &path, &sources, &facts, &catalog).is_err());
    for (kind, skipped) in [
        (std::io::ErrorKind::NotFound, true),
        (std::io::ErrorKind::InvalidData, false),
    ] {
        facts.postgres_mut().statements.insert(
            path.clone(),
            Err(Arc::new(PreparationError {
                message: Arc::from("saved source cannot be read"),
                source_kind: Some(kind),
            })),
        );
        assert_eq!(
            scan_file(&root, &opts, &path, &sources, &facts, &catalog).is_ok(),
            skipped
        );
    }
    facts
        .postgres_mut()
        .statements
        .insert(path.clone(), Ok(Arc::new(Vec::new())));
    assert!(scan_file(&root, &opts, &path, &sources, &facts, &catalog).is_err());
    let embedded = root.join("exact-origins.ts");
    assert!(scan_file(&root, &opts, &embedded, &sources, &facts, &catalog).is_err());
}
