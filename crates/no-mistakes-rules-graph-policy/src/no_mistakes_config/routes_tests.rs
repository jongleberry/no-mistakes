use super::tests::fixture;
use super::*;
use no_mistakes_core::config::v2::load_v2_config;

#[test]
fn check_routes_pass_fixture_produces_no_findings() {
    crate::tests::ensure_installed();
    let root = fixture("check-routes-pass");
    let files = [
        root.join(".no-mistakes.yml"),
        root.join("crates/a/src/lib.rs"),
        root.join("crates/core/adapter.rs"),
        root.join("docs/readme.md"),
    ];
    let findings =
        no_mistakes_core::codebase::rules::run_filesystem_rules_with_files(&root, None, &files)
            .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn check_routes_fail_fixture_reports_exact_yaml_lines_and_respects_suppression() {
    let root = fixture("check-routes-fail");
    let config = load_v2_config(&root, None).unwrap();
    let files = [
        root.join(".no-mistakes.yml"),
        root.join("crates/a/src/lib.rs"),
        root.join("crates/core/adapter.rs"),
    ];
    let raw = check_with_files(&root, &config, &files).unwrap();
    let raw_lines: Vec<(usize, &str)> = raw
        .iter()
        .map(|finding| (finding.line, finding.message.as_str()))
        .collect();
    assert_eq!(
        raw_lines,
        vec![
            (
                25,
                "rules[0] (no-mistakes-config).options.checkRoutes[0].files[0]: missing file `crates/a/src/missing.rs`"
            ),
            (
                29,
                "rules[0] (no-mistakes-config).options.checkRoutes[1].expect[0]: unknown check `unknown-check` in `checks.commands`"
            ),
            (
                31,
                "rules[0] (no-mistakes-config).options.checkRoutes[2].files[0]: check route mismatch for `crates/core/adapter.rs`: expected [crate-validation], got [crate-contract]"
            ),
            (
                35,
                "rules[0] (no-mistakes-config).options.checkRoutes[3].files[0]: check route for `crates/a/src/lib.rs` missing required check(s) [other-check] (got [crate-contract, crate-validation])"
            ),
            (
                35,
                "rules[0] (no-mistakes-config).options.checkRoutes[3].files[0]: check route for `crates/a/src/lib.rs` triggered forbidden check(s) [crate-validation] (got [crate-contract, crate-validation])"
            ),
            (
                41,
                "rules[0] (no-mistakes-config).options.checkRoutes[4].files[0]: check route mismatch for `crates/core/adapter.rs`: expected [other-check], got [crate-contract]"
            ),
        ]
    );

    crate::tests::ensure_installed();
    let suppressed =
        no_mistakes_core::codebase::rules::run_filesystem_rules_with_files(&root, None, &files)
            .unwrap();
    assert!(
        !suppressed.iter().any(|finding| finding.line == 41),
        "line 41 should be suppressed: {suppressed:?}"
    );
    assert_eq!(suppressed.len(), 5, "{suppressed:?}");
}

#[test]
fn check_routes_options_validate_rejects_invalid_shapes() {
    crate::tests::ensure_installed();
    let root = fixture("check-routes-pass");
    let parse_error = |yaml: &str| {
        let mut config = NoMistakesConfig::default();
        config
            .rules
            .push(no_mistakes_core::config::v2::schema::RuleDef {
                rule: RULE_ID.to_string(),
                scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
                options: serde_yaml::from_str(yaml).unwrap(),
                ..Default::default()
            });
        let config_path = root.join(".no-mistakes.yml");
        no_mistakes_core::codebase::rules::validate_options::validate_rule_options(
            &root,
            &config_path,
            &config,
            &|_| None,
        )
    };
    let empty_files = parse_error("checkRoutes:\n  - files: []\n    expect: [a]\n").unwrap_err();
    assert!(empty_files.to_string().contains("files must not be empty"));

    let no_assertion = parse_error("checkRoutes:\n  - files: [a.rs]\n").unwrap_err();
    assert!(no_assertion
        .to_string()
        .contains("must set at least one of expect, include, or forbid"));

    let blank = parse_error("checkRoutes:\n  - files: [' ']\n    expect: [a]\n").unwrap_err();
    assert!(blank.to_string().contains("must not be blank"));

    let unknown = parse_error("unknownKey: true\n").unwrap_err();
    assert!(unknown.to_string().contains("unknown field `unknownKey`"));
}

#[test]
fn check_routes_skip_always_controls_always_command_matching() {
    let root = fixture("check-routes-pass");
    let mut config = load_v2_config(&root, None).unwrap();
    config.rules[0].options = serde_yaml::from_str(
        "checkRoutes:\n  - files: [docs/readme.md]\n    expect: [always-check]\n",
    )
    .unwrap();
    let files = [root.join(".no-mistakes.yml"), root.join("docs/readme.md")];
    let tracked = super::tracked_rels(&root, &files);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let context = super::context::Context::new(&root, &config, &files, &sources);
    let findings = super::routes::lint(&config, &tracked, &context).unwrap();
    assert!(findings.is_empty(), "{findings:?}");

    config.rules[0].options = serde_yaml::from_str(
        "checkRoutes:\n  - files: [docs/readme.md]\n    skipAlways: true\n    expect: [always-check]\n",
    )
    .unwrap();
    let context = super::context::Context::new(&root, &config, &files, &sources);
    let findings = super::routes::lint(&config, &tracked, &context).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("got []"));

    config.rules[0].options = serde_yaml::from_str(
        "checkRoutes:\n  - files: ['../outside.rs', '.', '/abs.rs']\n    expect: [always-check]\n",
    )
    .unwrap();
    let context = super::context::Context::new(&root, &config, &files, &sources);
    let invalid = super::routes::lint(&config, &tracked, &context).unwrap();
    assert_eq!(invalid.len(), 3, "{invalid:?}");
    assert!(invalid
        .iter()
        .all(|finding| finding.message.contains("invalid repository-relative path")));
}
