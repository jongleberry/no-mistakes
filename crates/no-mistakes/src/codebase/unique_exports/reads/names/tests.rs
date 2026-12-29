use super::Names;

#[test]
fn two_readers_cover_every_origin_but_member_paths_still_need_traversal() {
    let mut names = Names::default();
    assert!(names.should_follow("entry", false, false));
    assert!(names.should_follow("entry", true, false));
    assert!(!names.externally_read("entry"));
    assert!(names.should_follow("entry", true, true));
    assert!(names.externally_read("entry"));
    assert!(!names.should_follow("entry", true, true));
    assert!(names.should_follow("entry", false, true));
    assert!(names.should_follow("other", true, true));
}

#[test]
fn shared_barrel_keeps_the_export_read_through_a_cycle() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unique-exports-shared-barrel/fixture");
    let findings = crate::codebase::unique_exports::analyze_project(&root, None, None).unwrap();
    let names: Vec<_> = findings
        .iter()
        .map(|finding| finding.export_name.as_str())
        .collect();
    assert_eq!(names, ["launch"]);
}

#[test]
fn shared_barrel_bounds_read_traversals_across_readers() {
    crate::diagnostics::ts_facts_hooks::ensure_registered();
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unique-exports-shared-barrel/fixture");
    let findings = crate::diagnostics::with_observer(Some(observer.clone()), || {
        crate::codebase::unique_exports::analyze_project(&root, None, None).unwrap()
    });
    let names: Vec<_> = findings
        .iter()
        .map(|finding| finding.export_name.as_str())
        .collect();
    assert_eq!(names, ["launch"]);
    let traversals = observer.snapshot().work["unique_exports.read_traversals"];
    assert_eq!(traversals, 4);
}
