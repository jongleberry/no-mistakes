mod cross_file_tests;
mod fixture_helper;

use std::path::PathBuf;

fn fixture_pair(category: &str, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(category)
        .join(name)
}

pub fn load_split_fixtures(name: &str) -> [PathBuf; 5] {
    let test_cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases");
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    [
        test_cases.join("codebase-analysis/scale-16/fixture/src/entry.mts"),
        test_cases.join("codebase-analysis/scale-16/fixture/src/deleted.mts"),
        fixtures.join(format!("samples/sql/{name}")),
        fixture_pair("samples", "pair/case.sql"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join("samples")
            .join("chained/case.sql"),
    ]
}
