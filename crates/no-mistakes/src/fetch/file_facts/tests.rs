use super::ParsedFileFacts;
use std::cell::Cell;

thread_local! {
    pub(super) static BUILDS: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn only_awaited_imports_trigger_semantic_builds() {
    let root = crate::test_support::fixture_root("fetch-awaited-import");
    for (file, expected) in [("app/page.ts", 0), ("data.ts", 1)] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        no_mistakes_ts_facts::ast::with_program(&path, &source, |program, source| {
            BUILDS.set(0);
            ParsedFileFacts::from_program_with_helpers(&path, &root, source, program, Some(&[]));
            assert_eq!(BUILDS.get(), expected, "{file}");
        })
        .unwrap();
    }
}
