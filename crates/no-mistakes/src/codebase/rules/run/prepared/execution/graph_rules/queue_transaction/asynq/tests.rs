use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::rule_set::registration::queues::transaction::asynq::input;
use crate::codebase::ts_source::FileInventory;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use std::path::Path;
use std::sync::Arc;

#[test]
fn asynq_input_failures_leave_valid_sources_available() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-no-enqueue-in-transaction/go-input");
    let copy = crate::test_support::materialize_saved_fixture(&fixture);
    let root = copy.path();
    let files = ["broken.go", "disappears.go", "worker.go"].map(|name| root.join(name));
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
        ("broken.go", "failed to parse"),
        ("disappears.go", "failed to read"),
    ]) {
        assert_eq!(warning.file, file);
        assert_eq!(warning.target.as_deref(), Some("unanalyzable"));
        assert!(warning.message.contains(reason));
    }
}
