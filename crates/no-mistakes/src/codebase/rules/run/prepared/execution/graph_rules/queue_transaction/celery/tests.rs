use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::host::GraphRuleRequest;
use crate::codebase::rules::rule_set::registration::queues::transaction::celery::{collect, input};
use crate::codebase::ts_source::FileInventory;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use std::path::Path;
use std::sync::Arc;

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
        .filter(|path| {
            input(
                &sources,
                root,
                path,
                Unanalyzable::Advise,
                None,
                &mut output,
            )
            .is_some()
        })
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
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/python-policy");
    let copy = crate::test_support::materialize_saved_fixture(&fixture);
    let root = copy.path();
    let files = [root.join("worker.py")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let shared = crate::codebase::check_facts::CheckFactMap::default();
    let cases = [
        (
            "report.yml",
            vec!["send_receipt", "unanalyzable"],
            Vec::new(),
        ),
        ("advise.yml", vec!["send_receipt"], vec!["unanalyzable"]),
        ("ignore.yml", vec!["send_receipt"], Vec::new()),
    ];
    for (cfg_name, expected_findings, expected_advisories) in cases {
        let cfg_path = root.join(cfg_name);
        let config = crate::config::v2::load_v2_config(root, Some(&cfg_path)).unwrap();
        let request = GraphRuleRequest {
            root,
            config: &config,
            config_path: Some(&cfg_path),
            shared: &shared,
            prepared_graph: None,
            dependency_graph: None,
            inferred_roots: None,
            sources: Some(&sources),
            tsconfig_catalog: None,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
        };
        let mut output = AnalysisDiagnostics::default();
        collect(&request, &mut output).unwrap();
        let finding_targets: Vec<_> = output
            .findings
            .iter()
            .map(|f| f.target.as_deref().unwrap())
            .collect();
        let advisory_targets: Vec<_> = output
            .advisories
            .iter()
            .map(|f| f.target.as_deref().unwrap())
            .collect();
        assert_eq!(finding_targets, expected_findings, "{cfg_name} findings");
        assert_eq!(
            advisory_targets, expected_advisories,
            "{cfg_name} advisories"
        );
        for item in output.findings.iter().chain(&output.advisories) {
            assert_eq!(item.file, "worker.py");
            assert_eq!(item.import.as_deref(), Some("delay"));
        }
    }
}
