use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_core::codebase::rules::disable_directive_audit::postgres::{
    locations::{collect, SqlText},
    AuditScope,
};
use no_mistakes_core::codebase::rules::disable_directive_audit::{
    analysis_gaps::AnalysisGaps, PreparedDisableDirectives,
};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_register_postgres::postgres::{
    sql_identifier_syntax::{Input, SqlCall},
    EmbeddedSqlOptions,
};
use no_mistakes_register_postgres::CheckFileFactsPostgresExt as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/unused-postgres-disable-directives/fixture")
}

fn sql() -> &'static str {
    include_str!(
        "../../../../test-cases/rules/unused-postgres-disable-directives/fixture/probe.sql"
    )
}

#[test]
fn postgres_directive_locations_require_selected_readable_matching_physical_comments() {
    let root = root();
    let path = root.join("probe.sql");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let selected = BTreeSet::from([path.clone()]);
    let scope = AuditScope {
        root: &root,
        rule: "postgres-required-predicates",
        selected: &selected,
        sources: &sources,
        selector_skipped: &BTreeMap::new(),
    };
    let mut comments = Vec::new();
    let text = |base| SqlText {
        sql: sql(),
        positions: &[],
        base,
    };
    collect(&mut comments, &scope, &path, text(1));
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].directive.line, 1);
    comments.clear();
    collect(&mut comments, &scope, &path, text(2));
    assert!(comments.is_empty());
    collect(
        &mut comments,
        &scope,
        &path,
        SqlText {
            sql: include_str!(
                "../../../../test-cases/rules/unused-postgres-disable-directives/fixture/clean.sql"
            ),
            positions: &[],
            base: 1,
        },
    );
    assert!(comments.is_empty());
    let excluded = AuditScope {
        selected: &BTreeSet::new(),
        ..scope
    };
    collect(&mut comments, &excluded, &path, text(1));
    assert!(comments.is_empty());
    let missing = root.join("missing.sql");
    let missing_scope = AuditScope {
        selected: &BTreeSet::from([missing.clone()]),
        ..scope
    };
    collect(&mut comments, &missing_scope, &missing, text(1));
    assert!(comments.is_empty());
}

#[test]
fn postgres_low_directive_audit_skips_missing_fact_profiles_and_source_inputs() {
    let root = root();
    let path = root.join("missing.ts");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let selected = BTreeSet::from([path.clone()]);
    let scope = AuditScope {
        root: &root,
        rule: "postgres-required-predicates",
        selected: &selected,
        sources: &sources,
        selector_skipped: &BTreeMap::new(),
    };
    let profile = EmbeddedSqlOptions::default();
    let mut facts = CheckFactMap::default();
    let sites = (no_mistakes_register_postgres::analysis_hooks::ANALYSIS_HOOKS
        .collect_directive_sql_sites)(
        &facts,
        &path,
        scope.rule,
        0,
        std::slice::from_ref(&profile),
        &sources,
    );
    assert!(sites.is_empty());
    facts
        .ts
        .insert(path.clone(), Arc::new(CheckFileFacts::default()));
    let sites = (no_mistakes_register_postgres::analysis_hooks::ANALYSIS_HOOKS
        .collect_directive_sql_sites)(
        &facts,
        &path,
        scope.rule,
        0,
        std::slice::from_ref(&profile),
        &sources,
    );
    assert!(sites.is_empty());
    let mut file = CheckFileFacts::default();
    file.postgres_mut().sql_identifier_syntax.profiles.push((
        profile.clone(),
        vec![SqlCall {
            span: (0, 1),
            line: 1,
            input: Input::Sql {
                text: sql().into(),
                source_span: (0, 1),
                holes: Vec::new(),
                parameterized: None,
                positions: Vec::new(),
            },
        }],
    ));
    facts.ts.insert(path.clone(), Arc::new(file));
    let sites = (no_mistakes_register_postgres::analysis_hooks::ANALYSIS_HOOKS
        .collect_directive_sql_sites)(
        &facts,
        &path,
        scope.rule,
        0,
        std::slice::from_ref(&profile),
        &sources,
    );
    assert!(sites.is_empty());
}

#[test]
fn unparsed_file_does_not_emit_unused_disable_directive() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links/parse-error"),
    );
    let path = root.join("a-disabled.tsx");
    let files = vec![path.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/react-no-nested-buttons-and-links/configs/parse-error.yml"
    ))
    .unwrap();
    let prepared = PreparedDisableDirectives::prepare(&root, &config, &files, &sources).unwrap();
    let mut facts = CheckFactMap::default();
    let unparsed = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        __s.parse_error = Some("1:1: syntax error: Unexpected token".into());
        __s
    };
    facts.ts.insert(path, Arc::new(unparsed));
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    let findings = prepared
        .findings_with_postgres(&config, &files, &sources, &facts, &[], &session)
        .unwrap()
        .findings;
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn incomplete_rule_file_pairs_do_not_emit_unused_disable_directives() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links/parse-error"),
    );
    let path = root.join("a-disabled.tsx");
    let files = vec![path.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/react-no-nested-buttons-and-links/configs/parse-error.yml"
    ))
    .unwrap();
    let prepared = PreparedDisableDirectives::prepare(&root, &config, &files, &sources).unwrap();
    let facts = CheckFactMap::default();
    let run = |failures: &[CheckFailure]| {
        let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
        for failure in failures {
            session.record_check_failure(failure.clone());
        }
        prepared
            .findings_with_postgres(&config, &files, &sources, &facts, &[], &session)
            .unwrap()
            .findings
    };
    let rule = "react-no-nested-buttons-and-links";
    let baseline = run(&[]);
    assert_eq!(baseline.len(), 1, "{baseline:?}");
    assert_eq!(baseline[0].rule, "unused-disable-directive");

    let mut file_failure = CheckFailure::new(rule, "could not parse the file");
    file_failure.file = Some(path.clone());
    assert!(run(&[file_failure]).is_empty());
    assert!(run(&[CheckFailure::new(rule, "missing catalog")]).is_empty());

    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    session.record_check_file_analysis_gap(rule, &path);
    assert!(prepared
        .findings_with_postgres(&config, &files, &sources, &facts, &[], &session)
        .unwrap()
        .findings
        .is_empty());

    let mut config_failure = CheckFailure::new(rule, "testDir could not be prepared");
    config_failure.file = Some(root.join("playwright.config.ts"));
    config_failure.property = Some("testDir".into());
    assert!(run(&[config_failure.clone()]).is_empty());
    for (gap, expected) in [(root.join("broken/graph.ts"), 1), (path.clone(), 0)] {
        let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
        session.record_check_failure_analysis_gaps(&config_failure, [gap]);
        session.record_check_failure(config_failure.clone());
        let findings = prepared
            .findings_with_postgres(&config, &files, &sources, &facts, &[], &session)
            .unwrap()
            .findings;
        assert_eq!(findings.len(), expected, "{findings:?}");
    }

    let mut unrelated = CheckFailure::new("postgres-no-offset", "could not parse the file");
    unrelated.file = Some(root.join("a-disabled.tsx"));
    let findings = run(&[unrelated]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-disable-directive");
}

#[test]
fn shared_sql_directive_inherits_only_selected_consumer_gaps() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-ddl-unanalyzable/paired"),
    );
    let path = root.join("failures.sql");
    let files = std::slice::from_ref(&path);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(files);
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/postgres-ddl-unanalyzable/paired/statements.yml"
    ))
    .unwrap();
    let prepared = PreparedDisableDirectives::prepare(&root, &config, files, &sources).unwrap();
    let run = |id: &str, file: Option<PathBuf>| {
        let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
        let mut failure = CheckFailure::new(id, "missing catalog");
        failure.file = file;
        session.record_check_failure(failure);
        let gaps = AnalysisGaps::new(&root, &session, BTreeSet::new());
        prepared.audit_locations(std::iter::empty(), &gaps)
    };
    for file in [None, Some(path.clone())] {
        let audit = run("postgres-explicit-columns", file);
        assert!(audit.findings.is_empty(), "{:?}", audit.findings);
        assert!(audit.incomplete_unused_paths.contains(&path));
    }
    for audit in [
        run("postgres-fk-index", None),
        run("postgres-explicit-columns", Some(root.join("schema.sql"))),
    ] {
        assert_eq!(audit.findings.len(), 1);
        assert_eq!(audit.findings[0].rule, "unused-disable-directive");
        assert!(audit.incomplete_unused_paths.is_empty());
    }
}
