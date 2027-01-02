use super::scan::{scan_scopes, ScanResult, UNUSED_DISABLE_DIRECTIVE};
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::rules::source_access::source_store_for_files;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn missing_guarded_workflow_reports_a_read_failure_only_during_hygiene_audits() {
    let root = super::tests::root();
    let path = root.join(".github/workflows/missing.yml");
    let sources = source_store_for_files(std::slice::from_ref(&path));
    sources.guard_workflows([path.clone()]);
    let scopes = BTreeMap::from([(path, FileCommentScope::default())]);
    let exclusions = SelectorExclusions::default();

    let ScanResult {
        comments,
        read_failures: failures,
        ..
    } = scan_scopes(
        &root,
        &exclusions,
        &scopes,
        &sources,
        true,
        None,
        &BTreeSet::new(),
    );
    assert!(comments.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].rule, UNUSED_DISABLE_DIRECTIVE);
    assert_eq!(failures[0].file, ".github/workflows/missing.yml");

    let ScanResult {
        comments,
        read_failures: failures,
        ..
    } = scan_scopes(
        &root,
        &exclusions,
        &scopes,
        &sources,
        false,
        None,
        &BTreeSet::new(),
    );
    assert!(comments.is_empty());
    assert!(failures.is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn ratchet_baseline_paths_exclude_unreadable_files_with_read_failures() {
    let root = super::tests::root();
    let unreadable = root.join("missing.sql");
    let readable = root.join("source.sql");
    let files = vec![unreadable.clone(), readable.clone()];
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: .no-mistakes-baseline.json\nrules:\n  - rule: postgres-no-offset\n    enabled: false\n    scope: repository\n    include: ['*.sql']\n",
    )
    .unwrap();
    let sources = source_store_for_files(&files);
    let prepared =
        super::PreparedDisableDirectives::prepare(&root, &config, &files, &sources).unwrap();
    assert_eq!(prepared.read_failures.len(), 1);
    assert!(!prepared.baseline_paths.contains(&unreadable));
    assert!(prepared.baseline_paths.contains(&readable));
}

#[test]
fn duplicate_body_audit_stops_before_parsing_files_after_timeout() {
    let fixture = crate::test_support::rule_fixture_root("test-no-duplicate-bodies")
        .with_file_name("review")
        .join("worker-ownership");
    let fixture = crate::test_support::materialize_saved_fixture(&fixture);
    let fixture_root = fixture.path().canonicalize().unwrap();
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = crate::codebase::analysis_session::AnalysisSession::new(Some(observer));
    let paths = session.visible_paths(&fixture_root);
    let sources = paths.source_store_for(&fixture_root);
    let files = paths.paths_for(&fixture_root);
    let (config, _) = session.config_with_path(&fixture_root, None).unwrap();
    let requested = ["circle.test.ts", "settings.test.ts", "triangle.test.js"]
        .map(|name| fixture_root.join(name))
        .into_iter()
        .collect();
    let mut audit = super::PreparedDisableDirectives::prepare_with_deferred_duplicate_bodies(
        &fixture_root,
        &config,
        &files,
        &files,
        &sources,
        Some(&session),
        &requested,
    )
    .unwrap();
    assert_eq!(audit.deferred_duplicate_bodies.len(), 3);

    let _deadline = crate::invocation::install_test_deadline(std::time::Duration::ZERO).unwrap();
    let error = audit
        .complete_deferred_audit(&sources, &session)
        .unwrap_err();
    assert!(error.to_string().contains("timed out"), "{error:#}");
    assert!(session.work_snapshot().parse_attempts.is_empty());
}

#[test]
fn repository_applications_merge_with_narrow_and_skipped_directive_scopes() {
    use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};

    let root = super::tests::root();
    let paths = [root.join("a.ts"), root.join("b.ts")];
    let repository = RuleDef {
        rule: "postgres-no-offset".into(),
        scope: Some(RuleScope::Repository),
        ..RuleDef::default()
    };
    let config = NoMistakesConfig {
        rules: vec![
            RuleDef {
                rule: "rust-max-lines-per-file".into(),
                include: vec!["a.ts".into()],
                ..repository.clone()
            },
            repository.clone(),
            RuleDef {
                rule: "postgres-lock-ordering".into(),
                enabled: false,
                selector_skipped: true,
                exclude: vec!["a.ts".into()],
                ..repository.clone()
            },
            RuleDef {
                rule: "server-route-client-boundary".into(),
                ..repository.clone()
            },
            RuleDef {
                enabled: false,
                selector_skipped: true,
                ..repository
            },
        ],
        ..NoMistakesConfig::default()
    };
    let mut exclusions = SelectorExclusions::default();
    exclusions
        .applications
        .insert("postgres-no-offset", BTreeSet::from([2]));
    exclusions.rules.insert("postgres-lock-ordering");
    let mut inventory_selections = 0;
    let scopes = super::scopes::comment_scopes(
        &root,
        &config,
        &paths,
        &[],
        |root, config, rule, files| {
            inventory_selections += 1;
            crate::codebase::rules::selected_rule_files(root, config, rule, files)
        },
        None,
        &exclusions,
    )
    .unwrap();
    assert_eq!(inventory_selections, 1);

    assert!(!scopes[&paths[0]]
        .selector_skipped
        .contains("postgres-lock-ordering"));
    assert!(scopes[&paths[1]]
        .selector_skipped
        .contains("postgres-lock-ordering"));
    for path in &paths {
        assert!(scopes[path].enabled.contains("postgres-no-offset"));
        assert!(scopes[path]
            .enabled
            .contains("server-route-client-boundary"));
        assert!(scopes[path].selector_skipped.contains("postgres-no-offset"));
    }
    assert!(scopes[&paths[0]]
        .enabled
        .contains("rust-max-lines-per-file"));
    assert!(!scopes[&paths[1]]
        .enabled
        .contains("rust-max-lines-per-file"));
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
