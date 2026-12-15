use super::{NativeSqlAdvice, NativeSqlAdviceCache};
use std::cell::Cell;

#[test]
fn advice_indexes_build_once_for_each_source_file() {
    let mut cache = NativeSqlAdviceCache::default();
    let builds = Cell::new(0);
    let build = || {
        builds.set(builds.get() + 1);
        NativeSqlAdvice::new(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-advice/src/helper.ts"
        )))
    };

    for file in ["src/helper.ts", "src/execution.ts", "src/helper.ts"] {
        cache.for_file(file, build);
    }

    assert_eq!(builds.get(), 2);
}
