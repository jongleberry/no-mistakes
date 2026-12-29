use std::cell::Cell;
use std::path::Path;

thread_local! {
    static TRAVERSALS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn record_traversal() {
    TRAVERSALS.with(|count| count.set(count.get() + 1));
}

fn count_traversals<T>(run: impl FnOnce() -> T) -> (T, usize) {
    TRAVERSALS.with(|count| count.set(0));
    let result = run();
    let traversals = TRAVERSALS.with(|count| count.replace(0));
    (result, traversals)
}

#[test]
fn shared_barrel_stops_traversing_after_two_readers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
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
