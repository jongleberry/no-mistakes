use super::Names;
use std::cell::Cell;

thread_local! {
    static TRAVERSALS: Cell<usize> = const { Cell::new(0) };
}

pub(in super::super) fn record_traversal() {
    TRAVERSALS.with(|count| count.set(count.get() + 1));
}

fn count_traversals<T>(run: impl FnOnce() -> T) -> (T, usize) {
    TRAVERSALS.with(|count| count.set(0));
    let result = run();
    let traversals = TRAVERSALS.with(|count| count.replace(0));
    (result, traversals)
}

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
fn shared_barrel_stops_traversing_after_two_readers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unique-exports-shared-barrel/fixture");
    let (findings, traversals) = count_traversals(|| {
        crate::codebase::unique_exports::analyze_project(&root, None, None).unwrap()
    });
    let names: Vec<_> = findings
        .iter()
        .map(|finding| finding.export_name.as_str())
        .collect();
    assert_eq!(names, ["launch"]);
    // Four readers (a.cjs, one.mjs, two.mjs, three.mjs) read `launch` through
    // index.cjs -> a.cjs, so stopping after two readers traverses each of the
    // two modules at most twice (4 total) instead of once per reader (8 total).
    assert_eq!(traversals, 4);
}
