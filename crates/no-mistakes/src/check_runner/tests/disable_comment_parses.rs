use super::run_all;
use std::path::PathBuf;
use std::sync::Arc;

/// Suppression reads the comments that the shared fact pass collected. It must not
/// parse the file again when the audit, which normally hands them over, is off.
#[test]
fn a_same_line_comment_needs_no_second_parse_without_the_audit() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/disable-directive-comments/fixture/audit-off")
        .canonicalize()
        .unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let lines: Vec<_> = result
        .rules
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(lines, [("src/pick.tsx", 5)]);
    let work = observer.snapshot().work;
    for metric in ["parse.files", "parse.files_after_extract"] {
        assert_eq!(work.get(metric), Some(&1), "{metric}: {work:#?}");
    }
}
