use super::*;
use crate::codebase::ts_source::FileInventory;
use crate::config::v2::Unanalyzable;

#[test]
fn celery_input_failures_leave_valid_sources_available() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/python-input");
    let copy = crate::test_support::materialize_saved_fixture(&fixture);
    let root = copy.path();
    let files = ["broken.py", "disappears.py", "worker.py"].map(|name| root.join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    std::fs::remove_file(&files[1]).unwrap();
    let mut output = AnalysisDiagnostics::default();
    let valid: Vec<_> = files
        .iter()
        .filter(|path| input(&sources, root, path, Unanalyzable::Advise, &mut output).is_some())
        .collect();
    assert_eq!(valid, [&files[2]]);
    assert!(output.findings.is_empty());
    assert_eq!(output.advisories.len(), 2);
    for (warning, (file, reason)) in output.advisories.iter().zip([
        ("broken.py", "failed to parse"),
        ("disappears.py", "failed to read"),
    ]) {
        assert_eq!(warning.file, file);
        assert_eq!(warning.target.as_deref(), Some("unanalyzable"));
        assert!(warning.message.contains(reason));
    }
    let src = sources.read_source_path(&files[2]).unwrap();
    let first = sources.python_module(&files[2], &src).unwrap();
    let second = sources.python_module(&files[2], &src).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
}

#[test]
fn celery_external_policy_routes_report_advise_ignore() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-review-fixes");
    let source = std::fs::read_to_string(fixture.join("celery_external_matrix.py")).unwrap();
    let module = no_mistakes_dynamodb_engine::python::syntax::parse(&source).unwrap();
    let options: Options = serde_yaml::from_str(
        "beginTransactions:\n  - { module: django.db.transaction, export: atomic }\n\
         publishers:\n  - { module: celery, export: delay }\n  - { module: celery, export: apply_async }\n\
         \x20 - { module: celery, export: send_task }\n  - { module: example.tasks, export: notify_order }\n",
    )
    .unwrap();
    let targets = options.targets().unwrap();
    let violations = walk::violations(&module, &source, &targets);
    let definite = violations
        .iter()
        .filter(|(_, _, k)| matches!(k, calls::FindingKind::Definite(_)))
        .count();
    let unanalyzable = violations
        .iter()
        .filter(|(_, _, k)| matches!(k, calls::FindingKind::Unanalyzable))
        .count();
    assert_eq!(definite, 1);
    assert_eq!(unanalyzable, 21);
    for (policy, exp_findings, exp_advisories) in [
        (Unanalyzable::Report, definite + unanalyzable, 0),
        (Unanalyzable::Advise, definite, unanalyzable),
        (Unanalyzable::Ignore, definite, 0),
    ] {
        let mut output = AnalysisDiagnostics::default();
        for (line, method, kind) in &violations {
            let finding = RuleFinding {
                rule: RULE_ID.into(),
                file: "celery_external_matrix.py".into(),
                line: *line,
                message: "msg".into(),
                import: Some((*method).into()),
                target: Some("unanalyzable".into()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            };
            match kind {
                calls::FindingKind::Definite(_) => output.findings.push(finding),
                calls::FindingKind::Unanalyzable => output.unanalyzable(policy, finding),
            }
        }
        assert_eq!(output.findings.len(), exp_findings);
        assert_eq!(output.advisories.len(), exp_advisories);
    }
}
