#[path = "cli_dynamodb_python_followups_snapshot.rs"]
mod cli_dynamodb_python_followups_snapshot;
use crate::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;
#[test]
fn dynamodb_access_safety_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety");
    let ts_fail = base.join("fixture/ts-fail");
    let ts_pass = base.join("fixture/ts-pass");
    let rust_fail = base.join("fixture/rust-fail");
    let rust_pass = base.join("fixture/rust-pass");
    let unresolved = base.join("fixture/unresolved");
    let neutral = base.join("fixture/neutral-factory");
    let scope = base.join("fixture/factory-scope");
    let fallback = base.join("fixture/fallback");
    let aliases = base.join("fixture/alias-policy");
    let shadow = base.join("fixture/metadata-scope");
    let metadata = base.join("fixture/metadata");
    let controls = base.join("fixture/helper-controls");
    let configs = base.join("configs");
    let mutations = base.join("fixture/response-mutations");
    let loops = base.join("fixture/loop-scope");
    let proof = base.join("fixture/retry-proof");
    let effects = base.join("fixture/retry-effects");
    let alternate_subsets = base.join("fixture/alternate-subsets");
    let guarded_backoff = base.join("fixture/guarded-backoff");
    let labeled_block = base.join("fixture/labeled-block-retry");
    let forwarded_leftovers = base.join("fixture/forwarded-leftovers");

    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety",
        &[
            (
                "retry-effects",
                effects.clone(),
                effects.join(".no-mistakes.yml"),
            ),
            (
                "alternate-subsets",
                alternate_subsets.clone(),
                alternate_subsets.join(".no-mistakes.yml"),
            ),
            (
                "guarded-backoff",
                guarded_backoff.clone(),
                guarded_backoff.join(".no-mistakes.yml"),
            ),
            (
                "labeled-block-retry",
                labeled_block.clone(),
                labeled_block.join(".no-mistakes.yml"),
            ),
            (
                "forwarded-leftovers",
                forwarded_leftovers.clone(),
                forwarded_leftovers.join(".no-mistakes.yml"),
            ),
            (
                "metadata",
                metadata.clone(),
                metadata.join(".no-mistakes.yml"),
            ),
            (
                "metadata-scope",
                shadow.clone(),
                shadow.join(".no-mistakes.yml"),
            ),
            ("fallback", fallback.clone(), fallback.join("ignore.yml")),
            (
                "alias-policy",
                aliases.clone(),
                aliases.join(".no-mistakes.yml"),
            ),
            (
                "alias-policy-ignore",
                aliases.clone(),
                aliases.join("ignore.yml"),
            ),
            ("alias-ignore", shadow.clone(), shadow.join("ignore.yml")),
            ("loop-scope", loops.clone(), loops.join(".no-mistakes.yml")),
            (
                "factory-scope",
                scope.clone(),
                scope.join(".no-mistakes.yml"),
            ),
            (
                "neutral-filtered",
                neutral.clone(),
                neutral.join(".no-mistakes.yml"),
            ),
            ("neutral-full", neutral.clone(), neutral.join("full.yml")),
            (
                "helper-controls",
                controls.clone(),
                controls.join(".no-mistakes.yml"),
            ),
            (
                "unresolved",
                unresolved.clone(),
                unresolved.join(".no-mistakes.yml"),
            ),
            (
                "unresolved-report",
                unresolved.clone(),
                configs.join("unresolved-report.yml"),
            ),
            (
                "unresolved-ignore",
                unresolved.clone(),
                configs.join("unresolved-ignore.yml"),
            ),
            (
                "response-mutations",
                mutations.clone(),
                mutations.join(".no-mistakes.yml"),
            ),
            ("ts-fail", ts_fail.clone(), ts_fail.join(".no-mistakes.yml")),
            ("ts-pass", ts_pass.clone(), ts_pass.join(".no-mistakes.yml")),
            ("retry-proof", proof.clone(), proof.join(".no-mistakes.yml")),
            (
                "rust-fail",
                rust_fail.clone(),
                rust_fail.join(".no-mistakes.yml"),
            ),
            (
                "rust-pass",
                rust_pass.clone(),
                rust_pass.join(".no-mistakes.yml"),
            ),
            (
                "warnings-ignore",
                ts_fail.clone(),
                configs.join("warnings-ignore.yml"),
            ),
            (
                "warnings-report",
                ts_fail,
                configs.join("warnings-report.yml"),
            ),
            ("unused-allow", ts_pass, configs.join("unused-allow.yml")),
        ],
        &[],
        &[],
    );

    assert_eq!(reports["loop-scope"]["exitCode"], 1);
    assert_eq!(reports["neutral-filtered"], reports["neutral-full"]);
    assert_eq!(reports["neutral-full"]["exitCode"], 1);
    assert_eq!(reports["helper-controls"]["exitCode"], 0);
    assert_eq!(reports["unresolved-report"]["exitCode"], 1);
    assert_eq!(reports["unresolved-ignore"]["exitCode"], 0);
    assert_eq!(
        reports["unresolved"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(reports["alias-ignore"]["exitCode"], 1);
    assert_eq!(reports["ts-fail"]["exitCode"], 1);
    assert_eq!(reports["rust-fail"]["exitCode"], 1);
    assert_eq!(reports["warnings-report"]["exitCode"], 1);
    assert_eq!(reports["unused-allow"]["exitCode"], 1);
    assert_eq!(reports["ts-pass"]["exitCode"], 0);
    assert_eq!(reports["rust-pass"]["exitCode"], 0);
}

#[test]
fn dynamodb_access_safety_followups_check_json_snapshot() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let cursor = fixtures.join("conditional-cursor");
    let guarded = fixtures.join("guarded-cursor");
    let consistency = fixtures.join("gsi-consistency");
    let retry = fixtures.join("retry-loop-exit");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_followups",
        &[
            (
                "guarded-cursor",
                guarded.clone(),
                guarded.join(".no-mistakes.yml"),
            ),
            (
                "conditional-cursor",
                cursor.clone(),
                cursor.join(".no-mistakes.yml"),
            ),
            (
                "gsi-report",
                consistency.clone(),
                consistency.join("report.yml"),
            ),
            (
                "gsi-advise",
                consistency.clone(),
                consistency.join("advise.yml"),
            ),
            (
                "gsi-ignore",
                consistency.clone(),
                consistency.join("ignore.yml"),
            ),
            (
                "retry-loop-exit",
                retry.clone(),
                retry.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );

    for label in [
        "conditional-cursor",
        "guarded-cursor",
        "gsi-report",
        "gsi-advise",
        "gsi-ignore",
        "retry-loop-exit",
    ] {
        assert_eq!(reports[label]["exitCode"], 1, "{label}");
    }
}

#[test]
fn dynamodb_static_followups_match_at_both_job_counts() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/static-followups");
    let mut cases = Vec::new();
    for language in ["typescript", "rust"] {
        let root = base.join("languages");
        cases.push((language, root.clone(), root.join(format!("{language}.yml"))));
    }
    for name in [
        "conditions",
        "shared",
        "joins",
        "paginators",
        "review",
        "exits",
        "futures",
        "completion",
        "results",
        "cycles",
    ] {
        let root = base.join(name);
        cases.push((name, root.clone(), root.join(".no-mistakes.yml")));
    }
    crate::check_json_snapshot::assert_saved_fixture("dynamodb_static_followups", &cases);
}

#[test]
fn dynamodb_review_followups_check_json_snapshot() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/review-followups");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_review_followups",
        &[(
            "review-followups",
            fixture.clone(),
            fixture.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["review-followups"]["exitCode"], 1);
}

#[test]
fn dynamodb_return_certainty_check_json_snapshot() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/return-certainty");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_return_certainty",
        &[(
            "return-certainty",
            fixture.clone(),
            fixture.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["return-certainty"]["exitCode"], 1);
}

#[test]
fn dynamodb_composed_absence_check_json_snapshot() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/composed-absence");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_composed_absence",
        &[(
            "composed-absence",
            fixture.clone(),
            fixture.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["composed-absence"]["exitCode"], 1);
}

#[test]
fn dynamodb_cursor_and_retry_check_json_snapshot() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let cases: Vec<_> = [
        "cursor-logging",
        "var-retry-guard",
        "retry-restoration",
        "devin-review",
        "devin-switch-crash",
        "devin-switch-catch",
    ]
    .into_iter()
    .map(|name| {
        let root = fixtures.join(name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    })
    .collect();
    crate::check_json_snapshot::assert_saved_fixture("dynamodb_cursor_and_retry", &cases);
}

#[test]
fn go_native_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/go-native");
    let config = root.join(".no-mistakes.yml");
    let path = root.join("main.go");
    let source = std::fs::read_to_string(&path).unwrap();
    let expected =
        no_mistakes_dynamodb_engine::extract_file_facts(&path, "main.go", &source, &[]).unwrap();
    let report =
        no_mistakes::dynamodb_api::analyze(&no_mistakes::dynamodb_api::DynamodbAnalyzeOptions {
            root: Some(root.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(report.operations_count, 6);
    assert_eq!(report.files, [expected]);
    assert_saved_fixture("go_native", &[("go-native", root, config)]);
}

#[test]
fn go_scopes_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/go-scopes");
    let config = root.join(".no-mistakes.yml");
    let path = root.join("main.go");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts =
        no_mistakes_dynamodb_engine::extract_file_facts(&path, "main.go", &source, &[]).unwrap();
    let loop_lines: Vec<_> = facts
        .operations
        .iter()
        .filter(|op| op.in_loop)
        .map(|op| op.line)
        .collect();
    assert_eq!(loop_lines, [18, 22, 53, 69, 95, 105, 115]);
    let init = facts.operations.iter().find(|op| op.line == 131).unwrap();
    assert_eq!(init.table.known().map(String::as_str), Some("orders"));
    assert_saved_fixture("go_scopes", &[("go-scopes", root, config)]);
}

#[test]
fn asynq_input_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/go-input");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("asynq_input", &[("go", root, config)]);
}

#[test]
fn go_indirect_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/go-indirect");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("go_indirect", &[("go", root, config)]);
}

#[test]
fn go_aliases_paginators_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/go-aliases-paginators");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("go_aliases_paginators", &[("go", root, config)]);
}

#[test]
fn python_native_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-native");
    let config = root.join(".no-mistakes.yml");
    let path = root.join("app.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let expected =
        no_mistakes_dynamodb_engine::extract_file_facts(&path, "app.py", &source, &[]).unwrap();
    let report =
        no_mistakes::dynamodb_api::analyze(&no_mistakes::dynamodb_api::DynamodbAnalyzeOptions {
            root: Some(root.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(report.operations_count, expected.operations.len());
    assert_eq!(report.files, [expected]);
    assert_saved_fixture("python_native", &[("python-native", root, config)]);
}

#[test]
fn python_broken_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-broken");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("python_broken", &[("python-broken", root, config)]);
}

#[test]
fn celery_input_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/python-input");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("celery_input", &[("python", root, config)]);
}

#[test]
fn python_coverage_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-coverage");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("python_coverage", &[("python-coverage", root, config)]);
}

#[test]
fn python_review_fixes_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-review-fixes");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture(
        "python_review_fixes",
        &[("python-review-fixes", root, config)],
    );
}

#[test]
fn native_queue_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/native");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("native_queue", &[("native", root, config)]);
}

#[test]
fn native_reads_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/native");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("native_reads", &[("native", root, config)]);
}

#[test]
fn dynamodb_mixed_read_languages() {
    use no_mistakes::dynamodb_api::{analyze, DynamodbAnalyzeOptions};
    use no_mistakes_dynamodb_engine::facts::DynamoLanguage;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let report = analyze(&DynamodbAnalyzeOptions {
        root: Some(root),
        include: ["native/**", "ts-pass/**", "rust-pass/**"]
            .map(String::from)
            .to_vec(),
        ..Default::default()
    })
    .unwrap();
    for language in [
        DynamoLanguage::CSharp,
        DynamoLanguage::Swift,
        DynamoLanguage::Rust,
        DynamoLanguage::TypeScript,
    ] {
        assert!(report
            .files
            .iter()
            .any(|f| f.language == language && !f.operations.is_empty()));
    }
    assert_eq!(
        report
            .files
            .iter()
            .filter(|f| f.parse_error.is_some())
            .count(),
        2
    );
}

#[path = "cli_dynamodb_native_retry.rs"]
mod native_retry;
