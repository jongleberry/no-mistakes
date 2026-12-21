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
